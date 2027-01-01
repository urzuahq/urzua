---
Stable-Id: 01M6R3NK5J3T1JRZ9DY1C0PZJF
Version: '0.233'
Date: 2026-08-20
Status: Shipped
Realized-by: code:rust/crates/urzua-core/src/config.rs@sha256:818643401e685353b617b93f3fe44b4dfa4a28ab7662c4f8dfb29c157f6844ad, test:rust/crates/urzua-cli/tests/own_config_integration.rs@sha256:c526587db161234864150106f5c2c7eb0ba72113ca5f9f9b6c437743e4b3dfac, test:rust/crates/urzua-cli/tests/field_levels_integration.rs@sha256:255395e7d2caa34947cef28f463e2ec050e3eba798a4dc7573a3cad946fee1ae
Embodiment: Verified
Author: beauwilliams
Subject: '`.urzua/config.yaml` -- the schema for record types, required/known fields, and per-type behavior.'
Implements: RFC-1, RFC-11
Parent: SPEC-1
---
# SPEC-3 — Configuration: `.urzua/config.yaml`

## Purpose

Config-driven is the founding claim, and this file is where it is falsifiable. The same binary must
serve two codebases with different layouts, record types and role requirements without either
forking it. If v0 needs a code change to work in the second codebase, the "build it once instead of
three times" claim is in trouble — and that is a finding about the schema, not a config bug.

That makes this spec's real job to be **specific enough to fail**. A config vague enough to express
anything proves nothing.

**Phasing.** SPEC-2 Phase A needs only record types and their directories — a real file, so the
config path exists from the first commit, but not this surface. Required fields, roles, boundaries
and rule severities land in Phase B; `doctor` with it. The falsifiable claim above is tested in
Phase C, against the second codebase, and cannot be tested before then.

## Resolution

`.urzua/config.yaml`, written by `urzua init` (SPEC-5); `--config` overrides. The nearest
`.urzua/` at or above the cwd wins, so the tool works from a subdirectory of a monorepo without
arguments.

The file is read as UTF-8 YAML. A leading byte order mark is skipped, as it is in every record. A key
written twice under `rules:` or `record_types:` is a load error naming the key and the section, never
last-one-wins: a merge that left `header.required-fields: error` and then `off` would otherwise disable the
rule while `doctor` reported the config as parsing. (Other mappings keep their struct rules: a repeated
field of a declaration is already a parse error.)

The config sits in a directory rather than at the root because it is not the only thing the tool
owns: templates live beside it at `.urzua/templates/`, and derived state at `.urzua/cache/`, which
is gitignored. Templates in particular must not live inside the corpus — a template is invalid *as
a record* by construction, so a checker discovers it and reports errors on a file that is correct.
SPEC-5 §Layout carries the full argument.

**One config per repo, not per package.** Per-package configs would let two packages disagree about
what a record *is*, and the cross-package questions — does this identifier resolve, do these scopes
overlap — become unanswerable when each side is validated under different rules. Per-package
variation is expressed as scoped overrides within the one file, which keeps the disagreement
visible in a single diff.

## What is configurable

```yaml
record_type:
  - name: "adr"
    dir: "docs/adr"
    filename: "{number}-{slug}.md"
    statuses: ['Proposed', 'Accepted', 'Rejected', 'Withdrawn', 'Superseded', 'Deprecated']
    header_shape: "yaml-frontmatter"
    required_fields: {'always': ['Status', 'Date', 'Author', 'Deciders'], 'Accepted': ['Accepted']}
    roles: {'author_may_self_review': False}
boundary:
  - paths: ['packages/sdk/**']
    kind: "published"
    reason: "Published to the registry; identifiers here resolve to nothing for external readers."
rules:
  header.duplicate-key: "error"
  scope.matches-nothing: "warn"
```

Configurable: record types and their directories, filename patterns, status enums, required fields
**per type and per status**, role requirements, back-pointer patterns, boundaries, and the severity
of every rule.

`init` materializes these from a built-in profile rather than referencing one by name, so every
rule in force is a visible line someone can disagree with (SPEC-5 §Type selection).

Two details carry weight:

- **Required fields are keyed by status, not only by type.** A field that only exists once a
  decision has been accepted is the common case, and a config that can only say "required" or "not"
  forces every corpus to choose between a false error and no check at all.
- **Every rule's severity is configurable, but no rule can be configured out of existence.** A rule
  set for a corpus is a claim about that corpus; silently dropping a rule and reporting `ok` is the
  failure this project exists to eliminate. Downgrade to `off` is permitted and is *reported* in
  `rulesExecuted` as skipped, never omitted.
- **The header shape is declared per record type, never auto-detected.** RFC-10 rejects sniffing a
  shape from content, for the same reason a rule can't be voted into existence by majority: a
  misconfigured shape must fail loud (`no header-shaped region found`) rather than silently matching
  the wrong lines. `header_shape` defaults to `"yaml-frontmatter"` when omitted. `"yaml-frontmatter"`
  (RFC-16) is genuinely structured data, deserialized rather than line-recognized, and is the one
  shape with a reader, alongside `"none"` for a type with no header. The `"blockquote"` and
  `"bold-list"` shapes were removed (`MILE-85`): a config declaring either fails to load with an
  error naming the shape, and a record still written in one is reported as unreadable with the form
  named, so neither is mistaken for a record with no header. `header_layout` and the
  `header.layout-consistency` and `header.deprecated-shape` rules went with them.
- **A record type may declare how its revision log is found: `revision_log`** (`MILE-167`). Exactly
  one of `marker` (a whole line, blockquote marks aside, such as `**Revision log**`) or `heading`
  (the text of a markdown heading of any level, such as `Revision log`):

  ```yaml
  record_types:
    adr:
      dir: docs/adr
      revision_log: {heading: "Revision log"}   # or {marker: "**Revision log**"}
  ```

  The section opens at the first line that *is* the marker or heading, outside a fenced code block;
  a line that merely mentions the text (`The **Revision log** below ...`) does not open it, so prose
  cannot make a record read the wrong table. Omitted, the type uses the marker `**Revision log**`,
  so an existing repository is unchanged. A declaration naming both or neither, a blank identity,
  or one spanning lines is a load-time error naming the type. The declaration also takes
  `required: true|false` (`MILE-159`; `true` when omitted, so behaviour is unchanged): whether
  `urzua fix --apply` needs the section. Required, a record with no section fails that write with a
  message naming the identity looked for; `required: false` allows a record to have no log: the field is written without a
  row, and a `revision-log-absent` notice names the record. A record of such a type that has a log takes the row as any other does.
  `urzua supersede --apply` reads the flag the same way.
  `revision-log.change-class-required` reads the same flag (`BUG-50`): a record of a type that
  declares `required: true` and has no such section is a finding, with the `edit-section` `add` action naming
  the identity to add; a type that does not declare `required: true` (omitted, or `false`) is not held to a log by that
  rule, and its records without one are eligible and unexamined.
  `required` may stand alone (`revision_log: {required: false}`), leaving the identity at its
  default; an empty `{}` is still an error. `revision-log.change-class-required`,
  `urzua fix`'s revision row and the `skip_revision_log` option of `citation.path-exists` and `citation.resolution` all read it.
  The declaration also takes `version_bump: {field, classes}` (`BUG-51`), absent for every type
  unless written: a field name and the change classes (the revision log's Class column) that require
  that field to change. `revision-log.version-bump-required` reports a changed record that adds a row
  of one of those classes while its field equals the merge base's. `field` must be non-blank and
  `classes` a non-empty list of non-blank names, else the config fails to load; `version_bump` may
  stand alone like `required`. Enabling the rule when no type declares one is a load error.
  `version_bump` also takes an optional `initial`, a non-blank version: `urzua new` writes it into
  the `field` of a new record (`MILE-74`), and without it the field starts blank. `relation_fields`
  takes an optional `title` beside `date` and `author`: the field `new` fills with the record's
  title, subject to the same `config.relation-field-not-known` check.
  The declaration also takes four optional keys (`ADR-94`, `MILE-213`), each of which may stand alone:

  ```yaml
  revision_log:
    classes: [substantive, structural]   # the vocabulary
    class_column: Class                  # a header cell's name
    date_column: Date                    # a header cell's name
    tool_class: structural               # what fix writes
    evidence_class: evidence             # what re-pin rows carry (optional)
    narrative_column: Change             # a created log's narrative header (optional)
  ```

  Undeclared, each keeps today's behaviour from defaults held in the engine: `classes` is
  `[substantive, structural]`, the class is the row's last cell, the date is its first cell, and
  `tool_class` is `structural`; a type declaring none behaves exactly as before and the
  `change-class-required` message reads as it always did. `classes` is a non-empty list of
  non-blank names, distinct after stripping emphasis (`*`) and whitespace and compared
  case-sensitively (`structural` and `**structural**` are one name, `Structural` and `structural`
  are two); the `change-class-required` finding lists them. `class_column` and `date_column` name a
  header cell: a cell matches when, emphasis and whitespace stripped, it equals the name exactly
  (case-sensitive), in any position. A log whose header lacks a declared column, or has it more than
  once, is one finding on the record (`revision-log-column-unreadable`, with an `edit-section`
  action) and none of its rows is judged; `revision-log.version-bump-required` reports such a
  record unreadable, in the log now or at the merge base, and never reads it as an empty log. A row
  shorter than the class column has a blank class. A pipe written `\|` stays inside its cell, as in GitHub-flavoured Markdown. A row wider than the header (a cell holding an unescaped pipe) is one `change-class-required` finding naming the row and its cell count when a column is declared, and its columns are not guessed; undeclared, the class is the row's last cell as before. `class_column` and `date_column` may not name the
  same header. When `classes` is declared, every `version_bump.classes` entry and `tool_class` must
  be in it, and `tool_class` may be omitted only when the vocabulary has `structural`; a violation
  is a load error naming the type and the entry or key. `evidence_class` (optional, default
  `tool_class`) is the class of the rows `fix --rebaseline --apply`, `reverify --apply` and
  `fix --conflicts --apply` write; it must be in `classes` (the default pair when `classes` is
  undeclared), else a load error, and left out of `version_bump.classes` a re-pin needs no version
  bump (`ADR-67` amendment of 2026-11-16, `SPEC-8`). With `classes` undeclared, `version_bump.classes`
  is not checked against the default pair. A declared class absent from `version_bump.classes`
  requires no bump. A `class_column`, `date_column` or `narrative_column` holding `|` or a line
  break is a load error naming the key: a table header cell cannot hold one. `narrative_column`
  (optional, default `Change`, not blank) names the middle
  header cell of a log `fix --rebaseline --apply` or `fix --pin --apply` creates on a record that has
  none and whose type's template has no log section to copy (`SPEC-8`). These keys are additive and
  optional, so `schema_version` is unchanged.
- **A record type may declare that it is the suppression type: `role: suppression`** (`BUG-74`).
  The records of that type suppress the findings they name (`SPEC-10`); the engine reads this
  declaration and knows no type name:

  ```yaml
  record_types:
    exception:            # any name
      dir: docs/exceptions
      role: suppression
  ```

  At most one type declares it (two are a load error naming both), and `suppression` is the only
  value; any other is refused at load. **Fallback:** when no type declares a role, the type named
  `waiver` is the suppression type, so a config written before the declaration existed keeps its
  suppression unchanged. Once a type declares the role, a type merely named `waiver` suppresses
  nothing. A config with neither a declaring type nor a type named `waiver` has no suppression.
- **The suppression type may declare the fields a suppression needs to take effect:
  `effective_requires`** (`BUG-177`). A list of field names the type declares (`required_fields` or
  `known_fields`); only on the type with `role: suppression`:

  ```yaml
  record_types:
    waiver:
      role: suppression
      effective_requires: [Reason]
  ```

  A suppression whose listed field is absent, blank, a placeholder or pending (the type's
  `statuses.pending` vocabulary when it declares one) takes no effect: the finding it targets is
  reported again, and with `waiver.matches-nothing` enabled the waiver itself is reported
  (`waiver-ineffective`, naming the field). Omitted, a suppression needs only `Rule` and `Scope`, as
  before. An empty list, a blank or repeated name, a name the type does not declare, or the key on a
  type without the role is a load error.
- **The suppression type may declare where a suppression can be permanent: `permanent`**
  (`ADR-86`). A list with one entry per rule; only on the type with `role: suppression`:

  ```yaml
  record_types:
    waiver:
      role: suppression
      permanent:
        - rule: status.delivery-agreement
          reason_field: Category        # a field the type declares
          categories:
            - {name: docs-or-workflow-only}
            - {name: test-removed-by-decision, cite: required}
          cite_field: Justified-by      # a pointer field the type declares
  ```

  Declared, a suppression without `Expires` takes effect only if its `Rule` has an entry, its
  `reason_field` holds one of that entry's categories, and, for a category with `cite: required`, its
  `cite_field` names a record that resolves. Otherwise it suppresses nothing, its finding is reported
  again, and with `waiver.matches-nothing` enabled the waiver is reported (`waiver-ineffective`,
  naming the unmet requirement). **Declaring the key closes permanence for every rule it does not
  list.** A suppression with an `Expires` is unaffected, and `check` adds an info notice
  (`permanent-waivers`) counting the permanent suppressions in effect by category. Omitted, a
  suppression without `Expires` is allowed for any rule, as before. The engine names no category, rule
  or field. A load error: the key on a type without the role, an empty list, a rule this build does
  not ship or one listed twice, a `reason_field` or `cite_field` the type does not declare, a
  `cite_field` that is not one of its `pointer_fields`, an empty, blank or duplicated category list,
  or a category with `cite: required` and no `cite_field`.
- **A record type may declare the files in its directory that are not its records:
  `exclude_files`** (`MILE-150`). A list of bare file names, matched exactly against the files
  directly in the type's `dir`, for a file that lives beside the records without being one (an index
  `README.md`, a `_template.md`):

  ```yaml
  record_types:
    adr:
      dir: docs/adr
      exclude_files: ["README.md"]
  ```

  A named file is never loaded as a record, so it is in no rule's population and not in
  `filename.identity-pattern`'s file census, and a change to it is not a change to a governed record
  for the diff gate. Only the named file is excluded: any other file in the directory that is not a
  record is still a record that failed to match, and `filename.identity-pattern` still reports it.
  An entry that is empty, `.`, `..`, or holds a path separator or a glob character (`/`, `\`, `*`,
  `?`, `[`) is a load-time error naming the record type, because it would exclude nothing. An entry that
  names no file directly in the type's `dir` is reported by `type.dir-matches-nothing` as a warning
  naming the type and the entry, so a stale exclusion is visible. Omitted or empty, the type loads
  as it always did.
- **A record type may own several directories: `extra_dirs`** (`MILE-130`). A list of directories
  beside `dir`, each a directory in the same sense as `dir` (its `.md` files, not its subtree,
  `RFC-35`):

  ```yaml
  record_types:
    adr:
      dir: docs/adr
      extra_dirs: [docs/adr-archive, packages/web/adr]
      prefix: ADR
  ```

  `dir` and every `extra_dirs` entry are one identity namespace. Records in any of them are the
  type's records; ids, pointers, `identity.collision` and `filename.identity-pattern` see one
  population, so `ADR-7` in `docs/adr-archive` resolves from a pointer in `docs/adr` and collides with an
  `ADR-7` in `docs/adr`. `urzua new` writes to `dir` and numbers past the highest id in any of the
  directories, and past a number claimed in any of them on another local or remote-tracking ref. An
  entry is validated like `dir` (it names a directory below the repository root, written in canonical form: no `./` or empty component and no trailing `/`, so `./docs/adr`, `docs/adr/` and `docs//adr` are load errors that name `docs/adr`); a directory listed
  twice, and a directory owned by two types, are load errors; an `extra_dirs` entry that does not
  exist is reported by `type.dir-matches-nothing`, and `urzua new` numbers without it and says so in a
  `notices` entry. `exclude_files` names files in any of the directories. Two types sharing a prefix remain
  refused: the namespace is one type's.
- **A record type's directories may be recursive: `recursive`** (`RFC-35`, `MILE-254`). With
  `recursive: true`, `dir` and every `extra_dirs` entry hold records in every folder beneath them as
  well as directly in them, so records can be filed by year or by team without listing each folder:

  ```yaml
  record_types:
    adr:
      dir: docs/adr
      recursive: true   # docs/adr/2026/ADR-9-x.md and docs/adr/team/infra/ADR-3-y.md are ADRs
  ```

  Every folder is one identity namespace with the others, so a number used in two folders is an
  `identity.collision`. Discovery, `type.record-outside-declared-dir`, the diff gate, the
  untracked-record inclusion (`discovery.include_untracked`) and `urzua new`'s numbering (working
  tree, other refs and sibling worktrees) all read the nested folders. `urzua new --in <folder>`
  writes into a chosen folder the type owns (SPEC-12). A recursive directory that contains another
  declared directory, of the same type or another, is a load error naming both: two types would
  otherwise claim one record. A folder beneath a recursive directory reached through a symbolic link
  is not entered. Omitted or `false`, a type owns its directories alone, as before. A glob in `dir`
  is not supported.
- **A record may be a folder: `layout: folder` with `entry`** (`ADR-111`, `MILE-380`). With

  ```yaml
  record_types:
    skill:
      dir: skills
      layout: folder
      entry: SKILL.md   # skills/pdf/SKILL.md is the record; skills/pdf/scripts/run.py an attachment
  ```

  each folder directly in `dir` (or, with `recursive`, at any depth beneath it) that holds the entry
  file is one record, read from that file, and every other file in the folder is an attachment of the
  record; a folder record inside another record's folder is its own record, and its files are not the
  outer record's attachments. The record's path is its entry file; its id is read from the folder name
  as a file record's is from its file name: under the default convention or a declared `identity`
  pattern (`skills/SK-7-pdf/SKILL.md` is `SK-7`), or under `identity: {from: name}` as the folder name
  itself (`SK-pdf`, `ADR-112` point 1), with `identity.field` judged against it. Pointer and narrative
  fields, `urzua graph`, `urzua explain`, the editor hook (`check --stdin-path`), `urzua export` and
  the duplicate-id check read a folder record as any other. `urzua new` writes `<dir>/<name>/<entry>`
  (numbered past every folder of the type, on every ref and in sibling worktrees), `migrate
  filenames` leaves a folder record alone (`folder-record`), and `citation.path-exists` accepts a
  cited path that resolves relative to the record's folder. Three rules, on by default once any type
  declares `layout: folder` and `not-enabled` otherwise:

  - `folder.entry-missing` (error): a folder in the type's directory holding a tracked file but not
    the entry file, named. Under `recursive`, a folder holding only folders groups records and is not
    examined; a folder inside a record folder belongs to that record. A path directly in the
    directory, outside every record folder (a stray entry file, or a symlinked folder, which git
    tracks as one path and discovery never enters), is reported on the directory, naming the path,
    unless `exclude_files` names it. Its population counts folders, the directory included.
  - `folder.attachment-missing` (error): a markdown link in the entry file or a markdown attachment
    that resolves, relative to the file holding it, to a path inside the folder with no tracked file
    there, naming the link target and, when not the entry file, the file holding it. A link with a
    scheme, an absolute path, a `$` path template or only a fragment, or inside fenced code or an
    inline code span, is not read. Inline links and reference definitions (`[r]: scripts/run.py`)
    are read; a destination is percent-decoded and its parentheses balance, as in CommonMark.
  - `folder.attachment-unreferenced` (warning): an attachment that no markdown link and no path
    written in prose or code (`scripts/run.py`, `` `examples/` ``) in the entry file or another
    markdown attachment names; naming a folder names every file beneath it.

  The attachment rules count attachments, and `check` reports `examined.attachments`, present only
  when a type declares `layout: folder`, so a declaration that matched nothing reads as zero. `entry`
  must be a bare markdown file name; `layout: folder` without `entry`, or `entry` without `layout:
  folder`, is a load error, as is a `layout: folder` directory containing another declared directory.
  Omitted, `layout` is `file` and discovery is unchanged. `check --stdin-path` judges a governed
  record's entry file, not an attachment (it reports `not-run` for one), so a broken link added in a
  markdown attachment is found by a full `check`, not by the editor hook.
- **A record type may declare its document model: `identity`, `fields` and `sections`**
  (`RFC-33` layer 1, `MILE-98`). Three optional keys under a record type, each a mapping with a
  required `from`:

  ```yaml
  record_types:
    adr:
      dir: doc/adr
      identity: {from: filename, pattern: '^(?P<number>\d+)-(?P<slug>.+)$'}
      fields:   {from: prefix-lines}      # or yaml-frontmatter, none
      sections: {from: headings, depth: 2, items: true}
  ```

  `identity.pattern` is a regular expression over the file name without `.md`; it must compile and
  must capture the record number as `(?P<number>\d+)`. `sections.depth` counts heading levels from `##`
  (1 is `##` only, 2 adds `###`, up to 5) and defaults to 1; `items` defaults to `false`. An unknown
  `from`, an unknown key, an out-of-range `depth`, a non-boolean `items`, a blank or non-compiling
  `pattern` or a key present with no value is a load-time error naming the record type and key.

  **`identity` and `fields` drive record loading; `sections` is read by `section.required` and
  `section.shape`, and its structure keys by `section.duplicate`, `section.level-skipped` and `section.order`, down to the declared `depth`.** A type that declares none of the three loads, and is checked, exactly as it
  did before the declaration existed.

  - **`identity`.** The pattern, not the `TYPE-N-slug.md` convention, decides a record's identifier:
    `{prefix}-{number}`, with the type's `prefix` and the `number` capture as written, so
    `ADR-0001-slug.md` is `ADR-0001` and compares equal to `ADR-1`. The pattern must capture both
    `(?P<prefix>...)` and `(?P<number>...)`: a pattern without a `prefix` group is a load-time error
    naming the record type, because a bare `0001-slug.md` gets no identity (`RFC-46` was rejected; such
    a corpus is renamed to `TYPE-NNNN-slug.md`, and `MILE-120` reports the mismatch). A file name the
    pattern does not match, or whose `number` is not ASCII digits within a `u64`, has no identifier.
    The `prefix` capture also declares the type's H1 title form (`RFC-44`): the title opens
    `PREFIX-N`. A declaring type that breaks its own title form is a `filename.title-consistency`
    finding. The H1's id is read the way the file name's is (`BUG-32`): the declared `prefix`, a hyphen and an ASCII number, padded or not; any other leading token carries no id and is never reduced to digits. A type with no pattern keeps a strict read, a leading `PREFIX-N` or a bare `N`. `urzua new` reads the declaration too: it numbers by the pattern, fits the file name's
    zero-padding to it and opens the H1 with `PREFIX-N` (`SPEC-12`, `MILE-151`).
  - **`identity: {from: name}`** (`ADR-112`, `MILE-380`). The id is the file name without its
    extension, with no number: `cmds/done.md` of a type whose `prefix` is `CMD` is `CMD-done`. A name
    holds lowercase ASCII letters, digits and hyphens and is not all digits, so `CMD-done` never reads
    as `CMD-12`; a file name outside that grammar has no identifier, and `filename.identity-pattern`
    reports it with the name it would take. The declaration takes no `pattern`, and `from: filename`
    takes no `field`; either is a load-time error naming the type. `dir` and every `extra_dirs` entry
    are one namespace, so one name in two of them is an `identity.collision` naming both paths. A
    token is a reference to a name-id record (in a pointer or narrative field, or in prose) only
    where the configuration declares name ids for that prefix; a configuration declaring none reads
    exactly the references it did before. Pointer and narrative fields resolve a name id, and `urzua
    graph` shows the edge. A name id is compared exactly, never by numeric value. `field: <Field>`
    names a header field that must equal the name; `filename.title-consistency` reports a value that
    differs, naming the field, the value and the id, and examines no H1 for such a type (a name-id
    type with no `field` is out of that rule's scope). `check` reports `examined.name_ids`, the
    in-scope records whose id was read from a name, whenever a type declares name ids, so a
    declaration that matched nothing reads `0`. `urzua new` assigns no number for such a type
    (`SPEC-12`).
  - **`fields.from`.** Decides how header fields are read, overriding `header_shape`: `yaml-frontmatter`
    and `none` are the existing shapes (`blockquote` and `bold-list` were removed and fail the load,
    `MILE-85`), and `prefix-lines` reads bare
    `Key: value` lines between the title and the first `##` heading (a key is an ASCII letter then
    letters, digits, `-` or `_`; the colon is followed by a space or ends the line). `none` gates as
    `header_shape: none` does (`RecordTypeConfig::has_no_header`).

  - **`sections.unique_headings`, `sections.no_skipped_levels` and `sections.order`** (`MILE-104`). Three
    optional keys that declare a type's section *structure*, as against `required`, which declares
    which sections a type wants. Each is opt-in per type and read by one rule; a type that declares
    none of them is untouched, and a rule with no type declaring its key has nothing eligible. Their
    population unit is `record`. A record's `exempt_statuses` do not set it aside: a duplicated
    section is a broken document whatever was decided.

    ```yaml
    sections:
      from: headings
      depth: 2
      unique_headings: true      # section.duplicate
      no_skipped_levels: true    # section.level-skipped
      order: {from: template}    # section.order
    ```

    - `unique_headings: true` makes the same heading text twice at one level under one parent a
      `section.duplicate` error naming both lines. Headings are compared as exact text, whitespace
      trimmed and case-sensitive: `## Context` and `## context` are different headings. A `### Pros` under each of two different `##`
      sections is not a duplicate.
    - `no_skipped_levels: true` makes a section more than one level deeper than the one above it, or
      deeper than `##` with no section above it, a `section.level-skipped` error. Levels count from
      `##`, as `depth` does, and a heading deeper than `depth` is body text and never read. It needs a
      `depth` of at least 2: at depth 1 only `##` is a section and no level can be skipped, so the
      config does not load.
    - `order: {from: template}` makes a section that the type's template
      (`.urzua/templates/<type>.md`, the file `urzua new` writes from) places before one the record
      already showed a `section.order` error on that section's line. Order is judged among sibling
      sections sharing a parent. A section the template does not name is ignored, and a template
      section the record lacks is not reported: presence is `section.required`'s. Headings are matched
      by text alone and `sections.required` aliases are not consulted. A missing template, or one with
      no section down to `depth`, reads nothing, so each record of the type is a `section.order`
      error saying so, and stays eligible and unexamined; the rule never goes quiet because a template
      was deleted, and the finding gates `fail_on`. `template` is the only source; any other
      `from` is a load-time error.
    - A key that is not a boolean, an unknown `order.from` or an unknown key under `order` is a
      load-time error naming the record type and the key.

  - **`sections.required`** (`MILE-4`, `MILE-5`, `MILE-121`). A list of the `##` sections a record of
    the type must carry, each `{name: ...}` matched exactly against the heading text after trimming,
    with an optional content `shape`:

    ```yaml
    sections:
      from: headings
      required:
        - {name: Context}
        - {name: Options considered, shape: table-min-rows, min_rows: 2}
        - {name: Decision, shape: y-statement, marker: 'TL;DR'}
      exempt_statuses: [Withdrawn]
    ```

    `section.required` reports a missing section; `section.shape` checks the shape of a present one.
    Both are opt-in and a type that declares no `required` has nothing eligible. Their population
    unit is `section`: one `(record, required section)` slot, so a record missing a section is
    counted. A heading inside a fenced code block or an HTML comment (`<!-- ... -->`, on one line or
    several) is not a section. A requirement is at the `##`
    level unless it declares otherwise (see `level` and `under`).
    - `y-statement` reads one block and requires `In the context of`, `facing`, `we decided`,
      `to achieve` and `accepting` in it, matched case-insensitively on word boundaries (the phrase
      set is fixed, not declarable). With a `marker`, the block starts at the first line of the
      section containing it and runs to the next blank line or list item; a section without the
      marker, and a marker with no block after it, are each their own finding. With no `marker`,
      the block is the section's first paragraph. A leading `>` blockquote marker on a line is not part of
      the block, so a phrase that wraps across quoted lines still matches. Phrases outside the block never count.
    - `aliases` (optional, any shape; `MILE-165`) lists other `##` heading texts that satisfy the
      requirement, matched exactly after trimming: `{name: Decision, aliases: [Resolution]}`. The
      `name` is tried first, then each alias in order. Both rules follow the alias, and `urzua check`
      reports one `info` notice per (section, alias) naming the records that used it, so an alias
      in use is visible and never moves the exit code. A blank alias, one repeating the `name` or
      another alias, or a heading that two requirements claim, is a load-time error.
    - `preamble: true` (optional; `MILE-165`) lets a `y-statement` whose `marker` is declared be read
      from the preamble, the text before the first `##` heading, when the section itself is absent:
      `section.required` is then satisfied and `section.shape` judges the preamble with the same
      check, reporting its findings as the preamble's. It applies only when the section and its aliases
      are absent and the marker is in the preamble; a preamble without the marker leaves the
      section missing. It needs shape `y-statement` with a `marker` (without one, the block would be
      the H1's first paragraph) and is a load-time error otherwise.
    - `level` and `under` (optional, any shape; `MILE-98`) make a deeper heading visible to the section
      rules. `level` is the heading level the requirement sits at, from 2 (`##`, the default) to 6;
      `under` names the heading one level up it must sit beneath: `{name: Pros and cons, level: 3,
      under: Options}` asks for a `### Pros and cons` inside the `## Options` section, and a
      `### Pros and cons` under another `##` does not satisfy it. A `###` is a section of its own
      range, ending at the next heading of the same or a shallower level, and is also part of the
      `##` body around it. A requirement without `under` is satisfied under any parent at its level,
      and an `##` heading never satisfies a `###` requirement or the reverse. A `level` the type's
      `sections.depth` does not reach (`depth` must be at least `level - 1`), a `level` outside 2 to 6,
      a blank `under`, or an `under` on a `##` requirement is a load-time error rather than a
      requirement that can never match. The same name at a different level or under a different
      parent is not a duplicate. A type that declares no `level` is read exactly as before whatever its
      `depth`.
    - `table-min-rows` requires a table with at least `min_rows` (an integer of 1 or more) data rows;
      a data row with every cell empty does not count, the largest table in the section decides, and
      a table inside a fenced code block is not read.
    - `exempt_statuses` lists statuses of a record that made no decision (`MILE-7`). Such a record is
      counted eligible and unexamined by both rules, not asked for the sections: set aside on purpose,
      so `config.scope-matches-nothing` does not report it (`BUG-187`). It is matched exactly against
      the type's declared status field. A record whose header cannot be read is counted unreadable,
      never assumed exempt, and a record with no status is not exempt. A listed status that no
      record of the type holds sets nothing aside, and `type.dir-matches-nothing` reports it, naming
      the type and the status (a type with no records at all is left to that rule's other checks).
      Declaring it without
      `required`, a blank status, a duplicate section name, an unknown `shape`, `min_rows` missing
      from or `marker` misplaced on a shape, or an unknown key, is a load-time error.
    - Presence and shape are all either rule knows: neither judges whether a section's content is
      true or sufficient.

  `section::parse_sections_to_depth` (`section.rs`) splits a record body into its sections down to
  `sections.depth`, each with its level, its parent and its line range (`parse_sections` is the
  depth-1 reading, `##` only).

- **A record type may declare companion field pairs: `companion_fields`** (`BUG-41`). An optional
  list under a record type, each entry exactly two distinct relation role keys (`status`,
  `embodiment_state`, `embodiment_locator`, `supersession`); anything else is refused at load. The
  fields are the ones the type's `relation_fields` names for those roles (default literals
  otherwise). `config.companion-declaration-missing` reports a type that declares one field of a
  declared pair in `required_fields`/`known_fields` without the other, or neither. No pair is known
  to the engine; this repository declares `[embodiment_state, embodiment_locator]` for `adr` and
  `spec`.

  ```yaml
  record_types:
    spec:
      known_fields: [Embodiment, Realized-by]
      companion_fields:
        - [embodiment_state, embodiment_locator]
  ```

- **A record type may declare its status vocabulary: `statuses`** (`MILE-132`, `BUG-59`, `BUG-65`,
  `BUG-178`). An optional mapping under a record type. The field it describes is the type's `Status`
  role field (`relation_fields.status`, default `Status`):

  ```yaml
  record_types:
    bug:
      statuses:
        values:  [Open, Fixed, WontFix]   # every status the type allows; required unless `pending` is declared
        success: [Fixed]                  # terminal, the work was done
        failure: [WontFix]                # terminal, it ended without being done
        implementable: [Open]             # statuses at which code may implement the record
        claim_retained: []                # statuses that may keep an Implemented/Verified claim
        paused: []                        # non-terminal statuses a person writes to park work on purpose
        # superseded: Superseded          # the status that means replaced; needs a supersession link field
        initial: [Open]                   # where a new record may start (with transitions)
        transitions:                      # which statuses may follow each status
          Open: [Fixed, WontFix]
          Fixed: [Open]
        pending: [pending, "not yet written", {pattern: "^\\(pending"}]
        require: [{when: [Fixed], fields: [Regression-test]}]
        forbid:  [{when: [Open], fields: [Fixed-in]}]
  ```

  `values` must list at least one status unless the type declares `pending`: a type may declare `statuses: {pending: [...]}` and no `values` (a suppression type such as a waiver, whose `Reason` is a placeholder check and not a lifecycle). Such a type declares no status: nothing is `declared`, `success`, `failure`, `require`, `forbid`, `transitions` and `initial` have no status to name and are refused at load, `urzua new` leaves the status field blank, and `status.undeclared-value` reports any status a record of it holds, saying the type declares no values. A declaration of neither `values` nor `pending` is refused at load. A type declaring `values` loads and behaves as before. `success`, `failure` and `implementable` are optional and
  must be subsets of `values`; `success` and `failure` must not overlap. `implementable` names the
  statuses at which implementation of the record is permitted. It is independent of the terminals
  (an in-progress milestone is implementable and not terminal; an accepted decision is both), and
  the engine never infers it from `success`. `claim_retained` (optional, a subset of `values`) names statuses reached only after acceptance that may still carry an `Implemented` or `Verified` embodiment claim, such as `Superseded`; `embodiment.requires-accepted-status` allows the claim at `success` and `claim_retained` statuses. `require` and `forbid` are lists of `{when: [status, ...], when_field: {Field: [value, ...]}, fields:
  [field, ...]}`: each `when` entry must be in `values`, and each field must be in the type's
  `required_fields` or `known_fields` when the type declares `known_fields`. An entry declares `when`,
  `when_field` or both, and applies when every condition it declares holds (`MILE-319`): the status is
  one of `when`, and each `when_field` field holds one of its listed values (exact match; a value of
  several comma-separated elements matches when one element does). An entry with only `when_field`
  applies whatever the status, including a blank one. A `when_field` field must be in the type's
  `required_fields` or `known_fields` and may not be the status field (its values go in `when`), and
  when the field has a `field_values` vocabulary each listed value must be in it. A finding of an entry
  with a field condition names the triggering field and value (`Kind is bug, which requires 'Severity'`);
  an entry with only `when` keeps its meaning and message. `forbid` means the field is absent or blank. `status.required-field-missing` is on by default at `error` in a configuration where some type declares a `require` entry, and `status.forbidden-field-present` where some type declares a `forbid` entry (`MILE-326`); a configuration that names either rule keeps the level it gives, one that declares neither entry reports as before, and `urzua doctor` warns of an entry whose rule the configuration turns off. A status-only conflict keeps the wording "'F' is both required and forbidden at 'S'".
  A field may not be both required and forbidden for a record that could meet both entries (their
  statuses overlap and every field both condition on shares a value). A duplicate or blank entry, a
  status holding a line break or another control character (it is written on one header line; the state names of
  `embodiment` are held to the same), an unknown key, or a key present with no value is a load-time error naming the record type and `statuses`.

  ```yaml
  record_types:
    work:
      dir: docs/work
      required_fields: [Status, Kind]
      known_fields: [Severity, Parent]
      field_values: {Kind: [feature, bug, chore]}
      statuses:
        values: [Open, Done]
        require: [{when_field: {Kind: [bug]}, fields: [Severity]}]
        forbid:  [{when: [Done], when_field: {Kind: [chore]}, fields: [Severity]}]
  ```

  `field_values` (`MILE-248`, its enumerated-values part) is a per-type map from a declared field to
  the whole values that field may hold, such as `field_values: {Kind: [feature, bug, chore]}`.
  `field.value-not-declared`, on by default at `error` for a configuration in which some type declares
  `field_values` (and `not-enabled` otherwise, so a configuration without one reports as before),
  reports a record whose field holds a value outside the list, naming the field, the value and the
  allowed values. The comparison is exact, case included. A value of several comma-separated
  elements (a YAML list reads as one) has each element checked. A missing or blank value is not this
  rule's business: `header.required-fields` and `field.quality` judge presence and quality. The load
  refuses an empty map, an empty list, a blank entry or one with surrounding whitespace, an entry
  holding a comma, a value listed twice, a field in neither `required_fields` nor `known_fields`, the
  status field (its vocabulary is `statuses.values`), and a `pointer_fields` or `narrative_fields`
  field, which holds references. A value a field's vocabulary declares is a real value in that field: `field.quality` does not read it as a placeholder nor `field.pending` as a pending marker, even when it is one of those words (`todo`, `pending`). Each map value is a list today; another value type (a range, a
  pattern) can later be declared as a mapping beside it without changing this form.

  `field_formats` (`MILE-381`) is a per-type map from a declared field to the shape its value must
  have, for a field whose values are open: `{pattern: <regex>, forbid_pattern: <regex>, max_length:
  <n>, whole_value: <bool>}`, declaring at least one of the first three. `pattern` is a regular expression the value must match
  and `forbid_pattern` one it must not; both are unanchored (`^` and `$` match a whole value). The
  syntax is the Rust `regex` crate's, as for `identity.pattern` and the `pending` patterns.
  `max_length` is a positive count of characters (Unicode scalar values). `field.value-format`, on by
  default at `error` for a configuration in which some type declares `field_formats` (and
  `not-enabled` otherwise), reports a value breaking one, naming the field, the value (its first 60
  characters) and the declaration, one finding per declaration broken. Each element of a
  comma-separated value (a YAML list reads as one) is judged, as `field_values` judges them, so a
  limit on a list such as tags applies to each tag. A field that holds prose declares `whole_value:
  true` beside its keys (`MILE-401`): the value is then judged as one string, so `max_length: 1024`
  counts the whole `description` and a `pattern` of `^[A-Z]` is not broken by the part after a
  comma. `whole_value` defaults to false, is a boolean, and alone declares nothing (the entry still
  needs one of the three keys). A missing, blank, placeholder or pending
  value is not judged: `header.required-fields`, `field.quality` and `field.pending` report it, and
  its slot is counted eligible and not examined, so the population says how many values were
  examined. The load refuses an empty map, an entry declaring none of the three keys, an unknown key,
  a blank or invalid pattern (naming the field, the key and the regex error), a `max_length` of 0 or
  below, a field in neither `required_fields` nor `known_fields`, the status field and a
  `pointer_fields` or `narrative_fields` field.

  ```yaml
  record_types:
    skill:
      required_fields: [Status, name, description]
      field_formats:
        name: {pattern: '^[a-z0-9]+(-[a-z0-9]+)*$', max_length: 64}
        description: {max_length: 1024, forbid_pattern: '<[A-Za-z/]'}
  ```

  `schedule` (`MILE-410`) is a per-type block naming the header fields that hold a record's target
  date, estimate and priority: `{target: <field>, estimate: <field>, priority: <field>,
  priority_order: [<value>, ...]}`, every key optional and at least one declared. The engine names
  none of the fields; a repository chooses them. `target` holds a `YYYY-MM-DD` date, read by
  `schedule.past-target` and by `urzua roadmap`. `priority_order` lists the values of `priority`
  from most to least urgent: a value it does not list sorts after those it does, and with no
  `priority_order` a numeric priority sorts ascending. `urzua roadmap` orders the records of each wave
  and of the ready set by priority, then target date (earliest first, a missing or unreadable date
  last), then identifier, and carries `target`, `estimate` and `priority` on a record of a type that
  names them (`SPEC-2`). `schedule.past-target`, on by default at `info` for a configuration in
  which some type declares `schedule.target` (and not run otherwise), reports a record whose target
  is before today (UTC, or `--as-of`) while its status is not one its type declares `success` or
  `failure`. The load refuses a block that declares nothing, an unknown key, a blank field name, a
  field in neither `required_fields` nor `known_fields`, the status field, a `pointer_fields` or
  `narrative_fields` field, one field named by two keys, a `priority_order` with no `priority`, an
  empty or blank one or one listing a value twice, and a `target` on a type whose `statuses` declare
  no `success` or `failure` status, because a record that is done could not be told from one that is
  late. `urzua explain --types` lists the declaration.

  Two more keys of `schedule` are opt-in and examine nothing while absent. `require_priority:
  [<status>, ...]` lists the statuses at which a record must state its `priority`; the rule
  `schedule.priority-missing` (`warn`, on where a type declares the key) reports a record at one of
  them whose priority is missing or blank, a placeholder or pending, each worded apart. `max_in:
  {<value>: <n>, ...}` caps how many records of the type that are not done (status not in `success`
  or `failure`) may hold a priority value; the rule `schedule.priority-cap` (`warn`, on where a type
  declares the key) reports a value held by more than `n` as one finding naming the count, the cap
  and the records. The load refuses either key without `priority`, a `require_priority` that is
  empty or lists a status not in the type's `statuses.values`, and a `max_in` on a type whose `statuses` declare no `success` or `failure` status (a record done could not be told from one that is not), or that is empty, has no
  `priority_order`, names a value `priority_order` does not list, or caps a value at less than 1.

  ```yaml
  record_types:
    milestone:
      known_fields: [Target, Estimate, Priority]
      schedule:
        target: Target
        estimate: Estimate
        priority: Priority
        priority_order: [P0, P1, P2]
  ```


  `transitions` and `initial` (`MILE-144`, `ADR-72`) declare the type's lifecycle. `transitions`
  maps a declared status to the declared statuses that may follow it; a status with no entry is
  terminal, nothing may follow it. `initial` is the list of statuses a new record may start at, and
  is also where the engine starts when it asks which declared statuses can be reached. The two come
  together: either without the other is a load error, as is a status that is not in `values`, a list
  that repeats an entry, or a status listed as following itself. A type that declares neither has no
  lifecycle and no transition is judged. Two opt-in rules read it: `status.transition-allowed`
  compares a changed record's `Status` at the merge base with its `Status` in the change under check
  and reports an edge the graph does not list, or a new record outside `initial`; it needs `--base`
  and reports not-applicable without it. `status.unreachable-state` reports a declared status that no
  path from `initial` reaches; it judges the declaration and needs no `--base`. A record whose
  committed status is no longer declared is counted unreadable by the first rule, not judged. A record the change renamed is matched to its merge-base copy by `Stable-Id` and the same record id (`BUG-191`), so a slug rename is judged against the status it had before; a renumber, no `Stable-Id` or no match is new, and with several matches it is counted unreadable. This repository's policy is that an ADR or RFC enters at `Proposed` or `Draft` and is accepted in a later change, so its `initial` is that one status; a bug or milestone may be filed already finished, because the PR that fixes or delivers it files it. The
  The derived `blocked` value is the next declaration.

  `progress` (optional, `MILE-144`, `RFC-48`, `ADR-83`) names the statuses that claim the work has
  advanced, for example `InProgress` and `Done`; it must be a subset of `values`, deduplicated, and
  disjoint from `failure` and `blocked`. It may include a `success` status, because a record cannot
  finish before its dependencies do. `implementable` is not read for this: it means "code may cite
  it". `blocked` (optional) names the non-terminal statuses a person writes to say a record is
  waiting, for example `Blocked`; it must be a subset of `values` and disjoint from `success`,
  `failure` and `progress`. `RFC-48` computes `blocked` and never writes it, so a repository that
  follows it declares `progress` and no `blocked`, and no record states a waiting status; a type that
  still writes one declares `blocked` to have it checked both ways.

  `superseded` (optional, `ADR-117`) names the one status that means another record replaced this one. A
  type that omits it behaves as it did before the key existed. The type's supersession link fields are read
  from what it declares: the field `relation_fields.supersession` names (default
  `Supersedes / Superseded-by`) is one two-way field, unless it is a side of a `relation_pairs` entry the
  type carries, in which case the type has two link fields. The pair's `forward` field is then the one a
  replacement writes to name what it replaces and its `inverse` the one the replaced record writes; either
  side may be the field `relation_fields.supersession` names. Two words are defined from the declaration:
  a record is **accepted** at a `success` status other than the superseded one, and **was accepted** at one
  of those, at the superseded status or at a status `transitions` reach from a `success` one. A record
  whose status is any other declared one was never accepted; one with an unreadable header, an undeclared
  status or a type with no `success` status is neither, and no finding is built on it. Declaring the key
  turns on `relation.supersession-status` at `error` (`SPEC-2`; a configuration that names the rule keeps
  the level it gives, and `urzua doctor` warns when that level is `off`), and makes the one-sided link of a
  record that was never accepted `info`, in `relation.supersession-reciprocity` and, for a type that links
  with a pair, in `relation.pair-reciprocity`; `urzua fix` does not write the other side of such a link
  (`SPEC-8`). A pair that declares `provisional` keeps the level it declares. For such a type with a pair
  whose `reciprocity` is `required`, `relation.pair-reciprocity` judges the echo when it is on for the
  type and `relation.supersession-reciprocity` when it is not, so one missing echo is one finding. The load
  refuses a status that is not in `values`, and the key on a type that does not declare its link field in
  `required_fields` or `known_fields`. `urzua supersede` (`SPEC-2`) writes the links and the move together, and
  needs the key on the type of the record it moves. `urzua doctor` suggests the key, as `info`, to a type that declares a
  link field and not the key, and with it `relation.supersession-reciprocity` while that rule is off: the key does
  not turn reciprocity on, and without it a link on the replacement alone, and on a `--base` run the old record's
  forgotten status, go unreported. A link between two records is read by direction as soon as either type declares
  the key, so a type that shares the pair and has not opted in is held to the pair's other field when it names a
  record of one that has. A two-way claim on a record of a type with two link fields states no direction: the
  finding gives both possible fields and `urzua fix` writes neither. Two accepted records linked by a two-way field
  are reported only when both types declare the key, since otherwise the old one may have no superseded status to
  move to. Where `transitions` has no edge from the record's status to the superseded one, the finding says so and
  suggests no edit. The editor hook does not refuse the edit that accepts a record over that two-way finding
  (`SPEC-24`).

  `paused` (optional, `MILE-360`) names the non-terminal statuses a person writes to park work on
  purpose, for example `Paused`; it must be a subset of `values`, deduplicated, and disjoint from
  `success`, `failure`, `progress` and `blocked`, and each violation is a load error that names the
  status. It is the opposite of `blocked`: nothing blocks a paused record, a person stopped it. A
  record in a paused status exports `state: paused` and `ready: false`, is left off `urzua roadmap`'s
  `ready` list and the board's Ready column (it stays in its wave, and a record that depends on it
  still waits), and as a parent is not reported by `state_disagrees_with_children` or
  `status.children-agreement` for finished or started children, while a paused child under a
  finished parent still counts as open. The export's `state` and `ready` do not read `blocked`: a
  status declared only in `blocked` is `not-started` or `open` there, and `blocked` is read by
  `sequence.status-agreement` alone. A type that declares no `paused` is exported as before.

  With a sequencing relation declared in `roadmap.pairs` (below), a record is blocked when any record it
  depends on, in either field of a declared pair (a written `Blocks` counts), is not in a status its own
  type declares `success`. `success` is the one list of done statuses. A dependency in a `failure`
  status, with no `Status`, or whose type declares no `success` therefore blocks. The opt-in rule
  `sequence.status-agreement` reports a blocked record that states a `progress` status, and a status
  listed in `blocked` while nothing blocks the record; a blocked record in a status that claims no
  progress, `Planned` for instance, is correct. Only a type that declares `progress` or `blocked` is
  examined. The finding offers `edit-field` `set` on `Status`, carrying the declared blocked status as
  the value only when the type declares exactly one, the record is not in a `success` status, and the
  declared `transitions` (when any) allow the move. A value that cannot be computed is not guessed: a
  record in a `blocked` or `progress` status that would be reported unblocked is counted unreadable when
  it names a `Depends-on` value that resolves to nothing or to a record whose header cannot be read, or
  when a record that may write an inverse claim has an unreadable header; a type that declares only
  `progress` is guarded the same way. Enabling the rule with no `roadmap.pairs`, or with no type
  declaring `progress` or `blocked`, is a load error.

  A `pending` entry is a whole value (a string) or a pattern for a placeholder family that shares a
  stem and differs in a tail (`MILE-162`): the structured form `{pattern: "^\\(pending"}`, an ordinary
  regular expression searched in the trimmed value, so the author anchors it (`^`, `$`) and writes
  `(?i)` for case-insensitivity. A whole value is still compared case-insensitively. A value that
  matches no entry and no pattern is a real value. A pattern that is not a valid expression, is blank
  or repeated, or an entry with any other key (`{pattern, flags}`) is a load-time error naming the
  type and `statuses`.

  `statuses.delivery` (optional, `MILE-183`) holds a type's `Status` to its delivery evidence:

  ```yaml
  record_types:
    milestone:
      known_fields: [Realized-by]
      statuses:
        values: [Planned, InProgress, Blocked, Done, WontDo]
        success: [Done]
        failure: [WontDo]
        delivery:
          delivered_tiers: [Implemented, Verified]   # computed tiers that say the work exists
          unevidenced_tiers: ["Not started"]         # computed tiers that say nothing was delivered
          not_done: [Planned, InProgress, Blocked]   # statuses that say it is not done
          set_status: Done                           # what `urzua fix --apply` writes
  ```

  The tier is computed as `Embodiment` is, from the record's evidence field (the type's
  `Realized-by`, or its declared name for that role) and from source back-pointers, with drift
  ignored: drift says the evidence is stale, not that nothing was delivered. All four keys are
  required. A tier must be one of `Verified`, `Implemented`, `Specified`, `Not started` and may not
  be in both tier lists; `not_done` must be declared `values` and none of them a `success` or
  `failure` status; `set_status` must be a `success` status; the evidence field must be in the
  type's `required_fields` or `known_fields`. Any breach is a load-time error naming the type and
  `statuses`. A type declaring no `delivery` is not examined by `status.delivery-agreement`.

  A type that declares no `statuses` behaves exactly as before. A declaration is read by:

  - `status.undeclared-value`: a `Status` outside `values` (every `Status`, for a type that declares `pending` and no `values`).
  - `status.required-field-missing` / `status.forbidden-field-present`: a `require` field that is
    absent (`missing from the header`), empty, unedited template text or, when the type declares
    `pending`, one of its whole pending values (`MILE-153`) at the record's status, and a `forbid`
    field that carries a value. When the type declares `field_values` for an absent or empty `require`
    field, the message ends `(allowed: a, b)`, the form `field.value-not-declared` uses, and the
    suggested action carries the values as its value (`MILE-327`). Both read
    the status by exact comparison, as every other rule does. `pending` is the type's one declared
    placeholder vocabulary: `field.pending` and this rule read the same list, so `Unknown`, a dash
    or `none recorded` can be declared once and no longer satisfies a requirement. A type that omits
    `pending` keeps the old reading, where such a value is present.
  - `status.delivery-agreement`: `delivery`, as above. Evidence computing to a delivered tier under a
    `not_done` status is an error, and so is a `success` status whose evidence computes to an
    unevidenced tier. `urzua fix --apply` writes `set_status` for the first (`SPEC-8`); the second has
    no single correct value and is repaired by adding evidence.
  - `header.field-set-consistency`: the optional boolean `allow_extension_prefix` (`MILE-141`, `false`
    by default) exempts header keys beginning `x-`, in any case. The optional map `extension_prefixes`
    (`MILE-141`) names a record type and the prefix its extension keys begin with, used for that type
    in place of `x-`, in any case. A type the map does not name keeps the rule-level behaviour. Load
    refuses a prefix that is empty, holds whitespace or starts a field the type declares (compared
    in any case), and a type that is not declared or declares no `known_fields`, since the rule would
    read nothing for it. Either option is refused on any other rule at load.
  - `field.pending`: when `pending` is declared, a field is pending when its whole value (trimmed,
    case-insensitive) equals one of the whole-value entries or matches one of the pattern entries. It **replaces** the compiled-in match, which treats
    a value containing `pending` as a whole word as pending (`BUG-65`); `spending` and a path such as
    `docs/pending-settlement/x.md` (a token with a `/`) are real values, and a value that merely mentions the word is a
    real value. A type that omits `pending` keeps the compiled-in match. The rule's optional
    boolean `pending_until_required` (`MILE-169`, `false` by default) defers a pending value in a
    field some `statuses.require` entry names, until the record's status is one that requires it:
    the slot stays eligible and is counted unexamined. A field no `require` entry names is judged
    as before, and the option is refused on any other rule at load.
  - `field.quality`: the optional boolean `template_placeholders` (`BUG-22`, `false` by default). Declared
    `true`, a required field whose value is identical after trimming to the type's template text for that
    field is a Placeholder, where the template is `.urzua/templates/<type>.md` and its header is read for
    `field: value` pairs. The compiled-in placeholder tokens and the `nnnn` reference heuristic no longer
    apply to the rule, and a value is Pending only when the type's declared `pending` vocabulary says so. A
    type with no template is judged by that vocabulary alone. Declaring the option when no record type has a
    template is reported as a warning notice rather than a rule that reads nothing, and it is refused on any other
    rule at load. A template must therefore not carry a real default (a `Phase: 0` would flag every record
    that legitimately holds it); write the placeholder text a person is meant to replace.
  - `narrative-field.stale` and `claim.status-agreement`: when the *target's* type declares
    `statuses`, `success` and `failure` together are the finished statuses, in place of the rule's
    `terminal_statuses` / `closed_statuses` list, which stays the vocabulary for every target whose
    type declares none (`BUG-178`). The list is therefore optional once no record type needs it, that
    is when every type either declares `statuses` or declares no status field (a suppression type with no
    `Status`); a declared list is still validated, and the list is required again as soon as one type
    declares a status field and no `statuses`. `pointer.target-status`'s `not_in` is a separate policy and is
    unchanged.
  - `embodiment.back-pointer-decision-accepted`: a source back-pointer is judged against the cited
    type's `implementable` list. A type that omits it uses the rule's `accepted_statuses` option;
    with neither, the status is reported as unjudgeable, never passed (`MILE-133`).

### Accepted records nothing cites: `evidence.accepted-uncited` (`MILE-378`)

Opt-in, off unless declared. Every option is declared; the engine names no type, status or tier:

```yaml
rules:
  evidence.accepted-uncited:
    level: info
    types: [adr, spec]           # optional; omitted, every type
    statuses: [Accepted, Shipped] # optional; omitted, each type's declared `statuses.success`
    tiers: [test]                 # required: the evidence tiers that count
```

- `types` is the option every record rule takes. `statuses` lists status values compared as written;
  omitted, each record is judged against its own type's `statuses.success`, so a type that declares
  none contributes no record. A status no record holds is not an error: the rule reports eligible 0.
- `tiers` names evidence categories (`test`, `code`, `spec`, `record`, as `embodiment.tiers` uses
  them); an unknown name is refused at load, and an empty list is refused as a rule that can never
  report.
- A record is cited at a tier when its own `Realized-by` holds a locator of that category, read only
  for a category the `embodiment` declaration names, or, for `test`, when a `Verifies:` comment in a
  file under `embodiment.back-pointer-resolution`'s `test_paths` names it. Those comments are read
  only while that rule is enabled. The locator need not resolve; `embodiment.locator-exists` judges
  that.

## External ids: `citation.resolution`'s `external_ids`

A public standard number can share a record prefix (`RFC-4122` against an `RFC` record prefix) and
would otherwise be reported as a dangling citation. `citation.resolution` takes an optional
`external_ids` list of ids that are not records of this repository (`MILE-156`):

```yaml
rules:
  citation.resolution:
    level: error
    external_ids: ["RFC-4122", "RFC-4000..4999"]
```

- `citation.resolution` also takes the optional boolean `skip_revision_log` (`false` by default),
  with the meaning it has for `citation.path-exists`: an id cited in a record's revision log, the
  table under the type's declared `revision_log` identity, is not read and is not in the population.
  The rest of the record is still read (`MILE-156`).
- An entry is an exact id (`PREFIX-N`) or an inclusive numeric range (`PREFIX-LOW..HIGH`); numbers
  compare by value, so `RFC-04122` matches `RFC-4122`.
- The prefix must be one a record type declares. An entry under no declared prefix, a malformed
  entry, or a range whose start is after its end is a load-time error: it could never match, and a
  declaration that cannot fire is a silent no-op.
- A matching citation is counted in the rule's population as eligible and unexamined, not as out of
  scope, so it is visible in the report and never hidden, and `config.scope-matches-nothing` does not
  read a declared external id as a configuration that fails to reach its candidates (`BUG-186`). An id the list does not name is still resolved against the
  records and reported when it resolves to none. A declared external id wins over a record of the
  same id, so declare only ids no record answers to.

## Named, not cited: `citation.resolution`'s `non_reference_field`

A record can name an id without citing it as a reference: an example, a number minted and
retracted, a hypothetical corpus. `citation.resolution` takes an optional `non_reference_field`
naming a header field in which a record lists those ids (`BUG-190`, `ADR-75`):

```yaml
rules:
  citation.resolution:
    level: error
    non_reference_field: "Non-reference-ids"
```

```yaml
---
Status: Accepted
Non-reference-ids: ADR-72
---
```

- The field holds a comma-separated list of exact ids (`PREFIX-N`); there are no ranges. Ids compare
  by value (`ADR-072` is `ADR-72`) and the prefix is case-sensitive. Id parsing is the exact-id
  parsing of `external_ids`, so the two cannot disagree on what an id is.
- In a record that declares an id, a prose citation of it is counted as eligible and unexamined,
  neither resolved nor reported. In any other record the same id resolves as before. `external_ids`
  takes precedence. "Cited" means the prose the rule reads: an id appearing only in the header, a
  fenced block, or a revision-log row while `skip_revision_log` is on counts as uncited.
- A declared id the record never cites, and an entry that is not an exact id of a declared prefix,
  are findings on the record, naming the field, the entry and the line of the field.
- The option must name a field some record type lists in `known_fields` (or `required_fields`), and
  not a `pointer_fields`, `narrative_fields` or relation-role field, since those rules would resolve
  the ids as references; either failure is a load-time error. Other rules do not take the option.
- When a declared id resolves to a real record, `check` prints one aggregated `Info` notice naming
  the records and ids. A notice never changes the exit code.
- Adding the field to an Accepted record is a `structural` revision-log row, not an amendment.

## Declared, not parsed: `claim.status-agreement`'s `closes`, `strict` and `verb_claims`

A changeset fragment says which records it closes as data, in a frontmatter key, and
`claim.status-agreement` checks the data instead of a sentence (`BUG-66`, `ADR-85`):

```yaml
rules:
  claim.status-agreement:
    level: error
    claim_paths: [".changeset"]
    closed_statuses: ["Fixed", "Done"]   # the verb reading's list; see below
    closes: closes                       # optional: the frontmatter key; none declared, nothing below applies
    strict: true                         # optional, default false, needs closes
    verb_claims: false                   # optional, default true, needs closes; false stops prose being read
```

```yaml
---
default: minor
closes: [BUG-60, BUG-61]
---
```

- **`closes`** names the key. The engine knows no field name, record type or status: the listed ids
  resolve against whatever types the repository declares. It must be one key, not empty, with no
  whitespace, `:` or `#`. Declaring neither option leaves the rule exactly as it was.
- **`strict`** (`false` by default) makes a claim file that has a frontmatter block and lacks the
  key a finding (`claim.field-missing`), so a fragment that names a record without saying whether it
  closes it is caught. `closes: []` is the declaration that it closes nothing. `strict` without
  `closes` is a load-time error, and so is either option on any other rule.
- **`verb_claims`** (`true` by default, `ADR-88`, `MILE-197`) set to `false` turns the closing-verb
  reading off: no line of a fragment, frontmatter or body, is read as a prose claim, so only the
  `closes` field is a claim, and `check` prints an `Info` notice that the reading is off instead of
  a count. It is independent of `strict`, and the two compose: `strict` requires the key,
  `verb_claims` stops prose being read. A repository that turns prose off should keep `strict` on,
  because a fragment without the key then has no claim at all; with `verb_claims: false` and
  `strict` off, `check` adds a notice saying so. `verb_claims` without `closes` is a load-time
  error whether the value is `true` or `false`, and so is the option on any other rule. Absent, the
  reading is unchanged. Removing the reading from the engine is a separate decision.
- **`trailers`** (optional, a list of trailer keys) declares commit-message trailers as a
  second claim source, beside the fragment: `trailers: [Closes, Implements]`. The engine names no
  key. On a `--base` run each commit on `<merge base>..HEAD` is read as git parses its trailers, and
  a trailer whose key is declared (compared without case) claims to close each record reference in
  its value. The claim is judged as a closing-verb claim is (the record must be at a status its type
  declares terminal or `closed_statuses` lists) and has the same message,
  `claims to close MILE-1, but MILE-1 has Status Planned`, with the commit (`commit <hash>`) as the
  file and the line 1. Without `--base` no commit is read and a notice says so; with the option
  undeclared no commit message is ever read. An empty list, a blank or repeated key, or one with
  anything but letters, digits and hyphens is a load error, and so is the option on any other rule.
  The rule's level is the usual switch.
- **The value is one line:** a flow list `[A-1, B-2]`, a single id, or `[]`. Single or double
  quotes around an id are read as the id. The parser is deliberately small: it reads the `---`
  block the file begins with, reads only the declared key, and ignores every other key, including the
  release tool's own bump keys. A block list (`closes:` then `- ` lines), a list continued over
  several lines, a key written twice, an empty entry or a value that is not a record id is
  `claim.field-malformed`, naming the file and the key's line; it is never guessed at.
- **A listed id that resolves to no record** is `claim.id-unresolved`, an error. It applies only to
  ids from this field: a reference the closing-verb reading finds that matches no record is still
  skipped and counted as eligible and unexamined.
- **A listed record must be closed.** Closed is the type's declared `statuses` terminals (`success`
  and `failure`), never `closed_statuses`: a type declaring none has no declared close, so a record
  of it listed here is reported. An open record, or one whose status cannot be read, is an error
  naming the record and its status, with a suggested `edit-field` on that record's `Status`
  (`ADR-73`); the finding does not choose between closing the record and taking it off the list.
  Every claim file under `claim_paths` is read, with or without `--base`.
- **A file with no frontmatter block** (it does not begin with a closed `---` block) is not a
  fragment: it is counted out of scope in the rule's population and named in an `Info` notice, and
  never given a finding. That is how a `README.md` in the directory is excluded without the engine
  knowing its name. The exception is a file that tries to be a fragment and the release tool cannot
  read: one whose `---` fence is never closed, or with a blank line before the opening `---`. Under
  `strict` it is `claim.field-malformed` (the release tool rejects both with
  `could_not_read_changeset`); without `strict` it is read as no frontmatter, as before.
- **Prose is not read for this claim.** The frontmatter block is skipped by the closing-verb
  reading once `closes` is declared, so the key is not read again as the verb "closes". That reading
  still runs over the body, unchanged, as a deprecated convenience, unless `verb_claims: false` turns
  it off; `check` prints an `Info` notice with how many closing-verb claims it found, so a repository
  can see when it is safe to stop. Removing it is a separate decision.
- **The release tool must tolerate the key.** The pinned knope accepts a one-line list, a scalar
  and `[]`, ignores the key and gives the same bump and changelog, and rejects a block list and a
  list continued over two lines. `.github/scripts/knope-closes-compat.test.sh` runs the pinned knope
  over a fragment carrying the key (`make knope-closes-compat`; CI installs the pinned release) and
  fails if the installed version is not the pin. A workspace of several named packages was not
  tested; an adopter with one should run the same test before declaring the field.

## Cited issues and pull requests: `citation.issue-exists`

`citation.issue-exists` (`MILE-143`) checks that an issue or pull request number cited in a record's
references is in a snapshot file committed to the repository, so `check` never needs the network.
It requires `reference_sections` (as for `citation.path-exists`) and the structured option
`issue_refs`; there is no string mini-language (`ADR-64`):

```yaml
rules:
  citation.issue-exists:
    level: warn
    reference_sections: ["References"]
    skip_revision_log: true   # optional
    issue_refs:
      snapshot: ".urzua/known-refs.json"
      repository: "owner/name"
      forms: [number, url]
      fields: ["Found-in"]   # optional
      workers: 4             # optional
```

- `snapshot` is the file, relative to the repository root. `repository` is the GitHub repository it
  describes, `owner/name`, compared without regard to case. Both are load-time errors when absent,
  empty, absolute, containing `..`, or malformed; `forms` must be non-empty with no repeat, and
  only `number` and `url` exist. The option belongs to this rule alone.
- `number` reads `#123` in the section's prose outside inline code, not `owner/repo#123` (another
  repository), not an anchor link `[x](#123)`. `url` reads `https://github.com/owner/name/issues/123`
  and `/pull/123` of the declared repository only; another repository's link is not read. A form
  not listed is not read. Fenced blocks are never read.
- A number is held to the snapshot's issues and pull requests together, since GitHub shares one
  number space and redirects either kind of URL to the other.
- `skip_revision_log` behaves as for `citation.path-exists`.
- `workers` (optional, default 4) is how many pages of the listing `urzua refs refresh` requests at once
  when the first answer names its last page; an integer from 1 to 16, anything else a load-time error.
  It is a network setting, so it is configuration and not a constant (`ADR-101`, amendment of
  2026-11-15). A configuration without it requests four at once, as before the key existed. The last
  link is only a hint: when the last page it names still says another follows, the listing is followed
  one page at a time from there.
- `fields` (optional, absent by default) names header fields, as a type declares them, whose values
  are read for the same `forms` in addition to the `reference_sections`: a number in `Found-in` is
  held to the snapshot as one under `## References` is. A finding names the field and its header
  line. Each name must be non-blank, listed once and declared (`required_fields` or `known_fields`)
  by some record type; anything else is a load-time error, so a misspelt field cannot read nothing.
  A record without the field is not examined. Body prose outside `reference_sections` is not
  readable by an option: a bare `#N` there is as often an example, a heading counter or a quoted
  number as a citation, and a repository that wants a prose section checked names its heading in
  `reference_sections`.
- The snapshot is `{schema_version, repository, generated_at, issues, pulls}`, written by
  `urzua refs refresh` (`SPEC-1`) and committed. If it is absent, unparsable, of another
  `schema_version` or of another repository, the rule reports one finding on the snapshot path and
  counts every citation eligible and unexamined: it does not pass for want of its input.
- Staleness is visible, not silent: each finding names the snapshot's `generated_at` date and
  suggests the refresh, and `check` adds an info notice giving the date and the snapshot's size. A
  number cited before it exists in the snapshot is the expected case after opening an issue; refresh
  and commit.

## Cited paths: `citation.path-exists`

`citation.path-exists` (`MILE-143`) checks that a repository path cited in a record's references
exists. Where to look is configuration, not engine knowledge, so the rule requires
`reference_sections`:

```yaml
rules:
  citation.path-exists:
    level: warn
    reference_sections: ["References"]
    skip_revision_log: true   # optional
```

- `reference_sections` lists `##` heading texts, matched exactly after trimming. Only backtick-quoted
  code spans inside those sections are read; a record with no such section is out of scope.
- `skip_revision_log` is optional and `false` by default, so behaviour is unchanged unless declared.
  When `true`, each record's revision log (the line opening it under the type's declared
  `revision_log` identity, below, and the pipe table that follows, blockquoted or not) is not read,
  and the paths in it are not in the population. It exists for append-only history, whose rows name
  a path as it was when the row was written; the rest of the section is still read. It belongs to
  this rule and `citation.resolution` alone (`MILE-143`, `MILE-167`, `MILE-156`).
- A span is read as a path only when it is plainly one: no whitespace, a `/` present, ending in a
  file name with an extension or in `/`, not a URL or host-led path, not absolute, and no glob or
  placeholder character. A bare file name without a directory (`Makefile`) is not read. A trailing
  `:line` or `#anchor` is dropped; `./` and `../` resolve from the record's directory.
- A file exists when git tracks it and it is on disk; a directory exists when a tracked file is below
  it. The check is offline and deterministic. Cited issue and pull request numbers are not covered by
  this rule.

## Index artifacts: `index.freshness`'s `indexes`

`index.freshness` compares each declared index with the records of its type (`MILE-139`); `urzua
index` regenerates it (`MILE-152`):

```yaml
rules:
  index.freshness:
    level: error
    indexes:
      - path: "docs/adr/README.md"
        type: adr
        format: "- [{title}]({file})"
        begin: "<!-- urzua:index:begin -->"
        end: "<!-- urzua:index:end -->"
      - path: "docs/specs/README.md"
        type: spec
        format: "- [{id}]({file}) \u2014 {Status}, {Date}\n  {title}"
        begin: "<!-- urzua:index:begin -->"
        end: "<!-- urzua:index:end -->"
```

- `format` writes one entry. Its lines are separated by `\n`, so an entry may span several lines
  (a YAML mapping, or a link followed by a description); the artifact's non-blank lines are read
  that many at a time, and a block scalar's trailing newline is ignored. A blank line inside the
  format is refused, since blank lines are skipped when an index is read.
- Placeholders: `{id}`, `{file}` (the record's file name), `{title}` and `{Field}` for a declared
  header field, written by its exact field name (`{Status}`, `{Date}`; `MILE-164`). A field placeholder
  is filled from the record's header and checked against the index: a listed value that differs, or a
  record without the field, is a finding. The field must be in the index type's `required_fields` or
  `known_fields`: a placeholder naming anything else is a configuration error at load (a typo would
  otherwise compare nothing), and a name that is `id`, `file` or `title` is always the built-in one.
  Each placeholder appears at most once in the whole entry. An entry must name its record, by `{id}` or, when no id is written, by `{file}`;
  `{title}` alone is refused as ambiguous.
- `{title}` is the record's H1 without its identifier: a leading number (`# 12 -- Title`) or the
  record's own id (`# ADR-12: Title`, compared by value) is dropped with the separator after it.
- Only records with an identifier are the type's records: a README in the type's directory is not
  listed unless it is also declared as one.
- `urzua index` is read-only by default and reports each artifact as `current`, `stale` or `missing`;
  `--apply` rewrites the lines between `begin` and `end` (everything else is kept byte for byte), or
  the whole file when no markers are declared, and creates a missing artifact; the file is replaced
  through a temporary file and a rename, so a failed write leaves the old artifact. Entries are in record
  id order, so a second run changes nothing and reports `current`. A record that cannot fill a
  placeholder (no H1 for `{title}`, no `Date` header for `{Date}`), a file that is not text and a marker that is absent are
  failures naming the artifact, never a partial write.

## Scope declaration

Per RFC-11 §6, a record's scope is a declared field on the record, not a config key — config
supplies only the **default** scope for a record type and the resolver's globbing rules.

The distinction matters: a default written into a new record by `urzua new` is a value an author can
see and correct; a default applied silently at read time is a fact nobody reviewed.

## Exit threshold: `fail_on`

A top-level `fail_on` sets the lowest unwaived finding severity that makes `urzua check` exit 1 (`MILE-145`):

```yaml
fail_on: warning   # error (default) | warning
```

- **`error`** (the default, and the behaviour when the key is absent): only an error finding exits 1.
- **`warning`**: an unwaived warning also exits 1. A waived finding never does.
- An `info` finding (`level: info`, `ADR-87`) exits 0 under both values and never sets `blocking`.
- `fail_on: info` does not exist: `info` is the level below the line `fail_on` draws, and a repository
  that wants every finding to fail uses `warning` with rule levels `warn` or `error`.
- Any other value, including `info` and a different case, is refused at load, and the command exits 2.
- `urzua check --fail-on error|warning` overrides the key for one run, in either direction.
- Only the exit code changes. The report is byte-identical under either value: `blocking` and
  `status` keep meaning "an error", so a run that exits 1 on a warning shows `"blocking": false`.
  Read the exit code, not `blocking`, to know whether the threshold was crossed.

## Override log: `override_log`

A top-level `override_log` declares the committed log of editor-hook overrides (`ADR-78` item 1,
`MILE-188`), a repository-relative file path:

```yaml
override_log: .urzua/override-log.md
rules:
  override.unreviewed: warn
```

- **Format.** A Markdown table with the columns `Date`, `Name`, `Record`, `Field`, `Rule`, `Reason`
  and `Reviewed-by`, in that order, the same table shape as a record's revision log. Prose and
  headings around the table are free. The hook writes the file's introduction and header when the
  file does not exist, and appends one row for each finding it lets through, `Reviewed-by` blank.
- **Reviewed means a person has named themselves.** An entry is reviewed once its `Reviewed-by` cell
  names a person: a blank cell, a placeholder (`TBD`, `todo`, `name`, or a cell of only dashes) and a
  value the repository's record types declare as pending (their `statuses.pending` vocabulary, the
  one `field.pending` uses) are not a review, and neither is the word `pending` where no type declares
  a vocabulary. Setting it is an edit to the committed file, so the change is visible in the pull request
  that makes it. It is the smallest form that needs no git history, no record type and no second
  file: an alternative that asks whether a later commit acknowledged the entry would make the verdict
  depend on history a shallow checkout cannot see (the failure `ADR-69` names).
- **`override.unreviewed`** (`SPEC-2`) reads the file and reports each entry not reviewed in that
  sense as a warning on the log, naming the override, the record, the rule and the reason. A
  row with the wrong number of cells is a finding, never skipped. A declared log that does not
  exist, or that is not text, is reported and counted unreadable: it is never read as an empty log.
  The hook creates the file on the first override, so a repository that declares `override_log`
  commits the file with its header.
- **Declared, never defaulted.** Enabling `override.unreviewed` without `override_log` is a load
  error (exit 2), as is a value that is blank, absolute, ends in `/` or has a `..` component. Declaring
  `override_log` without the rule is allowed: the hook still records overrides, and nothing reports them.
- The hook (`SPEC-8`) is the only other reader of the key: it takes the top-level `override_log:` line
  from `.urzua/config.yaml`, and when it is absent it says the override is not recorded.

## The agent harness: `harness` and `authority`

A top-level `harness` declares the agent harness bundle a repository installs (`ADR-89`, `MILE-198`;
`urzua harness`, `SPEC-19`; the request, verdict and adapter layout are `SPEC-24`). An absent key installs
and enables nothing: `urzua harness install` with no `--adapter` writes nothing and says so in a notice.

```yaml
harness:
  adapters: [claude-code]            # installed when --adapter is not given
  instructions_file: AGENTS.md       # carries the marked block; the engine assumes no file name
  outside_writes: shared             # allow | shared | deny; undeclared acts as allow
  report_outside_writes: false       # say so when an allowed write outside the repository is not judged
  update_command: make urzua-install # optional: what the notice tells an agent to run
  guardrails:
    editor-hook:    {enabled: true, on_unjudged: allow, pending_pair: allow}   # allow | deny; allow | refuse
                    # output: {level: short}   # silent | short | verbose, and a part set on its own wins
    session-start:  {enabled: true}
                    # output: {version: warning}   # off | info | warning: the line saying the installed bundle is newer than this binary
    post-command:   {enabled: false, base: origin/HEAD, base_match: info}   # a ref; info | warning | error
                    # output: {level: short}   # silent | short | verbose; parts findings, detail, repeat
    acceptance:     {enabled: false, on_unjudged: deny, in_session: refuse}   # refuse | ask
    protected-paths: {enabled: false, on_unjudged: allow}
  limits:                            # optional; each key undeclared is its built-in value
    hook_timeout_seconds: 120
    paths_per_call: 512
```

- **`adapters`** is a list of adapter names, each a directory of the bundle embedded in the binary
  (`urzua harness adapters` lists them). An adapter this build does not embed is refused at install.
- **`instructions_file`** is a repository-relative path. The install writes one block between
  `<!-- urzua-harness:begin -->` and `<!-- urzua-harness:end -->`, adds the markers once at the end of the
  file when absent, never touches the text outside them and, run twice, yields identical bytes. Without
  the key no block is written and the install says so.
- **`outside_writes`** decides how an edit-tool write outside the session's repository is judged
  (`ADR-89` amendment of 2026-11-09, outside writes). `allow`, and the key undeclared, leave it to the
  repository that holds the file, so a linked worktree at a commit with no gates is an unjudged place to
  write. `shared` also judges the file of a linked worktree of the session's repository (its git toplevel
  is not the session's own and shares the session's `git rev-parse --git-common-dir`; a worktree nested
  inside the session's directory is one, a plain subdirectory is not) by its path relative to that toplevel against the
  session's acceptance and protected-path gates (a request with no content is still judged by its
  path), and a deny wins; a separate clone, a plain git repository nested inside the session's
  directory and a submodule share no common directory and stay unjudged, an accepted risk. `deny` refuses an agent's write outside the session's
  repository (a nested plain repository or submodule is outside) while any guardrail is enabled, except under **`allow_paths`**, a list of absolute or
  `~`-relative directories that `doctor` reports as read by nothing under any other value. A value other
  than the three, or a relative `allow_paths` entry, is a load error. `urzua init` proposes `shared`;
  `urzua doctor` warns when a guardrail is enabled and the key is undeclared; `shared` is recommended.
- **`report_outside_writes`** is `true` or `false` (default `false`; anything else is a load error). With
  `false` the editor hook says nothing about a write it allows whose every path, as written and as its
  symlinks resolve, lies outside the repository; `true` restores the notice that urzua did not judge it
  ("is outside the repository"). A refused write (`outside_writes: deny`, under `shared`, a gated move or protected path in a linked worktree, `on_unjudged: deny` for an agent) and an edit inside the repository it could not judge are
  reported either way (`SPEC-24`, `MILE-278`). The default is a behaviour change, not today's value: the
  maintainer chose it on 2026-11-16 ("yes hook should be silent by default and n config"), an exception to
  the rule of `ADR-101` that a new key's default equals the behaviour before it.
- **`update_command`** is an optional one-line command: printable text with no backtick, control character or
  U+2028/2029 (anything else is a load error). When the installed bundle is newer than the running binary, the
  session-start line and `harness status` read "update urzua: run `<command>`", and without it "update urzua". Only a
  binary that includes this change reads the key; an older one reports it as unknown (`MILE-428`).
- **`guardrails`** names which guardrails are on: a guardrail is on only when named with `enabled: true`.
  The names are `editor-hook`, `post-command`, `session-start`, `acceptance` and `protected-paths`. Only
  `editor-hook`, `acceptance` and `protected-paths` take `on_unjudged`: `allow` (the default for
  `editor-hook` and `protected-paths`; the edit proceeds with a loud message, `ADR-71`, `ADR-114` item 2,
  and CI's gate, which fails closed, judges the change) or `deny` (the default for `acceptance`, because an
  unjudged status gate is not a gate, and the opt-in for `protected-paths`; an agent's edit is refused while
  the guardrail cannot judge, a person's is allowed). A denying guardrail that cannot judge refuses an agent's edit to the protected
  paths too, including this file; a person repairs it by editing outside the agent harness (a plain editor
  or a terminal), where no hook runs. `urzua doctor` and the verdict's message say so.
- **`protected-paths.refuse_at_edit`** is a list of non-blank path entries, matched against a path as
  `authority.gates` `paths` entries are (case folded; anything else is a load error; `ADR-114` item 3, the
  amendment of `ADR-89` section 4). Declared, an agent's edit is refused only at a protected path one of its
  entries matches; an edit to any other protected path is allowed and reported after it by the post-command
  check, and `diff.decider-required` still asks a decider before it merges. The files the harness keeps
  (`.urzua/cache`, `.urzua/harness.lock`, the override log, the git directory) are refused whatever it says.
  Undeclared, every protected path is refused, the behaviour before the key (`ADR-101`).
- **`protected-paths.judge`** is a mapping: `command`, a non-empty list of non-blank strings (the argv, run
  with no shell in the repository root); `timeout_s`, a positive whole number of seconds, default 10;
  `on_error`, `escalate` (default) or `refuse`. `allow` and any other value are load errors, and another key
  is reported as unknown (`MILE-439`, the maintainer's decisions 4282 and 4297). A `command` that names a
  file in the repository runs that file as committed (`HEAD` at edit time, the merge base in CI), not
  as the work tree holds it. Declared on an enabled
  `protected-paths`, an agent's edit the guardrail would refuse is put to the command first, and in CI
  `diff.decider-required` puts each changed protected path to the judge of the merge base's configuration;
  the payload, the verdicts and what is never judged are in `SPEC-24`, "The protected-paths judge".
- **`acceptance.in_session`** is `refuse` or `ask` (anything else is a load error; `ADR-102`, amendments of
  2026-11-17). `refuse`, and the key undeclared, refuse an agent's move to a gated status as before. `ask` puts an
  agent's edit that moves one existing record into a status exactly one gate reserves, at the path as written, to the
  person through the agent host's permission prompt, with a reason built from values checked against the configuration
  and the record's cleaned title, and with a receipt row and the entered status's blank date fields added to the edit;
  nothing is stored for that route. Where the host shows no prompt (`ADR-105`), the main session's edit is instead refused
  with one question urzua wrote for the agent's question tool; an approving answer, read by the hooks `urzua harness
  install` adds on that tool, is kept for five minutes in `<git common dir>/urzua/approvals` and lets the next edit making
  the same move with the same proposed content in the same session through once, with its receipt row. Where the person
  cannot be asked at all, the edit is answered as without the mode or refused with what to do; an edit with
  another gated name (where its links lead, where a `..` after a link leads, a hard link) is refused
  and never asked about (`BUG-314`). With `ask`, where `require_evidence` requires evidence on the run (`true`, or `expected` on a run marked `--actors-expected`) and with no `--actors` file, `urzua check` reports a gated
  move whose record carries a receipt row for that move at `info`, as unverified; nothing else in the check changes, and
  CI never reads the row. A receipt row for a gated move is a row of the record's declared revision log, read as that log with its date and class columns, that is in the head copy and not in the base copy the check compares against (the record at the merge base), whose narrative begins "Recorded as approved in an agent session, not verified" followed by this record's id, the status the move leaves and the status it enters (`<id> <field> moved from '<from>' to '<to>'`), and whose date is the date the check reads for that row's change: the day of the commit that added it (the later of its author and committer days), or the evaluation date while it is uncommitted. The row is text and unverified: the name in it is not checked. Approving writes the file with the row; declining writes nothing; the person's own edits
  and the commit check behave as without the mode except for that row under a local `require_evidence`: accepted by the
  maintainer on 2026-11-17 ("I accept."). The key's name, the reason's wording, the row's text, the sanitising and the
  receipt-row definition were decided by the builder and the orchestrator on 2026-11-18, pending maintainer review.
- **`editor-hook.pending_pair`** is `allow` or `refuse` (anything else is a load error; `ADR-69` amendment of
  2026-11-16, `MILE-287`). It decides an edit whose only new error findings are `relation.pair-reciprocity` or
  `relation.supersession-reciprocity` findings that one edit of another record would satisfy (the other half of a
  reciprocal relation). `allow` lets it through and the message names the record, the field and value still
  required, and the `urzua fix --apply --ids <record>` command that writes it; `refuse` refuses it, and the
  refusal names the same command. Any other new error refuses either way, and the gates, `on_unjudged` and the
  override are unaffected. The one finding let through whatever this key says is `relation.supersession-status` on two
  accepted records linked by a two-way field, and only on the edit that accepts the record (`ADR-117`, `SPEC-24`). An unmatched pair left in the tree is still a `urzua check` finding, so the
  post-command hook reports it and pre-commit and CI block it. The default is `allow`, accepted by the maintainer on 2026-11-16 ("pad edit switch can be on by default", dictated for "paired edit switch"; confirmed: "Yeah, it should be on by default"): a deliberate exception to the `ADR-101` amendment of 2026-11-15, under which a configuration that does not declare a new key behaves as before. A configuration that wants the earlier refusal sets `refuse`. The key's name and values were decided by the builder on 2026-11-16, pending maintainer review.
- **`editor-hook.output`** is a mapping that sets what the editor hook says about an edit it judged
  (`MILE-426`, `ADR-78` amendment of 2026-12-14). `level` is `silent`, `short` or `verbose`; each other key is
  `true` or `false` and sets one part, winning over the level. Any other key or value is a load error.

  | Part | What it is | `silent` | `short` | `verbose` |
  |---|---|---|---|---|
  | `pass_line` | one line, `urzua: <path> ok`, on an edit nothing blocks | off | on | on |
  | `rules_ran` | the count of rules that ran, in the pass line | off | on | on |
  | `skipped_rules` | the enabled rules a single-record edit cannot judge, by name | off | off | on |
  | `warnings` | warnings and errors already on disk, one line each | off | on | on |
  | `info` | info findings, one line each; off, they are counted in the pass line | off | off | on |
  | `blocking_detail` | the full explanation under a block; the findings are listed either way | off | off | on |
  | `system_message` | the report shown to the person too, not only to the agent; a report carrying the drift or pending-pair note reaches the person whatever this says | off | off | on |

  The default is `short`, the maintainer's direction relayed by the central session on 2026-12-14 (ref 3664):
  "short by default, configurable". Like `pending_pair`'s default, this is a deliberate exception to the
  `ADR-101` amendment of 2026-11-15: a configuration that does not declare the key no longer gets the earlier,
  longer report; `level: verbose` gives it back. A hidden part is still counted where it can be (`2 warnings
  not shown`, `1 info`). What the level never hides: a block and its findings, an edit urzua did not judge, the
  history note when embodiment drift could not be judged, and the other half a relation pair still needs. So a
  quiet pass at `silent` stays distinguishable from an edit that was not judged (`SPEC-1`, no silent no-op).
  `urzua check` reports every rule, skipped ones included, whatever this key says. The part names and the
  `blocking_detail` scope were decided by the builder on 2026-12-14, pending maintainer review.
- **`post-command.output`** is a mapping that sets what the post-command check tells the agent and the person
  (`MILE-427`, `ADR-78` amendment of 2026-12-14, second). `level` is `silent`, `short` or `verbose`; each other key
  is `true` or `false` and sets one part, winning over the level. Any other key or value is a load error.

  | Part | What it is | `silent` | `short` | `verbose` |
  |---|---|---|---|---|
  | `findings` | the new findings in records the command changed, one line each, for the agent | off | on | on |
  | `detail` | the full explanation in place of one short line: the unjudged report to the person, the findings report to the agent | off | off | on |
  | `repeat` | a reason the command could not be judged, and the protected-path scan's file-cap note, said on every command rather than once per session | off | off | off |

  The default is `short`, the maintainer's direction, relayed by the central session on 2026-12-14: hook output "must be FULLY configurable and SHORT by default", and (ref 3712) "configurable, but correct by default". With no setting, a shell inside a submodule git cannot open is judged
  normally (`git status` compares a submodule's pointer and does not look inside it), so it prints nothing on a clean tree. What no level hides: a gated
  move, a gated deletion and a protected-path change, to the agent and the person; the gated paths an unjudged
  command changed, on every command; and the first report of each reason a command could not be judged, once per
  session. So a quiet command stays distinguishable from one that was not judged (`SPEC-1`, no silent no-op). The
  verdict's JSON (`verdict`, `message`, `findings`) is the same at every level. The part names were decided by the
  builder on 2026-12-14, pending maintainer review.
- **`post-command.base`** and **`post-command.base_match`** (`MILE-311`) set how the post-command report
  weighs a gated change (a gated status move, a gated deletion, or a change to a protected path) that holds
  exactly the content on a base ref. `base` is a git ref (default `origin/HEAD`, the remote's default branch
  as a clone records it); a blank value, or one starting with `-`, is a load error. After a command, each gated path the command changed
  matches when its working-tree mode (`120000` for a symlink, compared as its link text and never followed;
  `100755` for an executable file; `100644` otherwise) and the blob of its raw bytes (no filters run, so a filter cannot forge a match and a CRLF or filtered checkout does not match) equal the entry
  `git ls-tree <base> -- <path>` names; a path absent from both matches, and a status move matches only when
  the whole record file does. A command that changed the configuration file is judged by the `base` and
  `base_match` the baseline recorded before it, and nothing is lowered unless the configuration file itself
  matches that base; with no recorded rule, nothing is lowered. `base_match` is `info`, `warning` or `error`
  (default `info`; anything else is a load error) and is the level a matching change is reported at. A match lowers the level only when `base` is a
  remote-tracking ref (`refs/remotes/...`); with a local ref (`HEAD`, a branch, a tag, a commit id) matching
  paths are listed in one line at `error`, saying the match proves nothing. A change of `base` or `base_match`
  from the rule the baseline recorded is itself reported at `error` (and, with the configuration file
  unchanged, as an edited baseline), whether or not the configuration file is protected, and lowers nothing
  for that command. When
  every gated change matches, the report is one sentence naming their count, up to five of the paths and then
  how many more (all of them in the verdict's `base_match`), and the ref as configured (a remote-tracking ref
  that names another adds the branch it points at, as `origin/HEAD (origin/main)`; any other ref is called a
  local ref, as `the local ref HEAD`), and saying that nothing needs doing; a change that differs keeps level `error` and its full report, grouped under its gate
  with each gate named once, and the matching ones in the same command are summarised in one line. A base
  that does not resolve compares nothing, so every change keeps level `error`, and the report says there is no
  base ref to compare with. An invalid value of either key is a load error, as for the other guardrail keys
  (`on_unjudged`, `pending_pair`); the `NOT judged` report then names the changed paths the previous
  baseline protected. Every gated change is still
  printed: the comparison uses local refs, which the agent the report is about can move or commit to, so it
  is advisory and lowers only how loudly a change is reported, never whether; CI's `diff.decider-required`
  against the real remote is the guarantee. No other guardrail takes these keys.
- **A guardrail name the build does not ship is a load error.** A name under `harness.guardrails` that is
  not one of `editor-hook`, `post-command`, `session-start`, `acceptance`, `protected-paths` stops every
  command (`check` exits 2) with a message naming it and, when one is close, the nearest valid name
  (`acceptence`: did you mean `acceptance`?), because a misspelled gate leaves the one meant switched off
  while the file reads as protection (`ADR-89` amendment of 2026-11-07).
- **A key the build does not know, and a guardrail the chosen adapter cannot provide, are
  reported, never skipped.** The configuration still loads with an unknown `harness` key (or an unknown key
  inside a guardrail), so a typo does not stop every command; `urzua harness install` refuses (exit 2,
  nothing written), `urzua doctor` warns, and `urzua check` reports each one as a warning notice
  (`SPEC-2`; reported, not an error, so the exit code does not move). A guardrail turned on that no chosen adapter provides in this bundle version (`post-command`
  until its milestone lands) is installed around and reported by
  `install`, `status` and `doctor`. A value of the wrong type (`enabled: yes-please`, `on_unjudged:
  sometimes`, `adapters: claude-code`) is a load error.
- **`authority`** is the top-level table that says who may accept a record and who may change a protected
  path (`ADR-89` section 4, `MILE-200`); it has its own section below. `acceptance` or `protected-paths`
  enabled with no `authority` key, or with no gate of the kind it reads, is a load error (exit 2) naming
  the guardrail: a gate with nothing to enforce is not left to read as protection.
- The editor hook also reads `block_on` and `override_log` (above); the harness cores read them from this
  file, so the shell scripts that used to read them by line are no longer needed.
- **`limits`** sets the numbers that bound how much of one agent call the harness reads, and the editor
  hook's timeout (`ADR-101` amendment of 2026-11-15). Each key is optional and undeclared is the built-in
  value, so a configuration that declares none behaves as before. Every key but `hook_timeout_seconds`
  is a security floor (see below): a lower value is a load error naming the key and the floor. A key
  the build does not read under `limits`, or a value that is not a whole number, is a load error too,
  unlike an unknown key elsewhere under `harness`, because a misspelled raise would silently leave the
  floor. Raising a cap moves only the number: what lies beyond it is still an edit that was not judged,
  which the guardrail's `on_unjudged` decides. `urzua harness limits` prints every effective value; the
  translator reads them from it before it scans an MCP call, and keeps the built-in floor for any value
  it cannot obtain. `hook_timeout_seconds` is written into the installed hook entry by `urzua harness
  install` and `update`; a configuration that changes it leaves that entry out of date, which `urzua
  harness status`, `urzua doctor` and the session-start check report until `urzua harness update`.

  | Key | Default | Allowed | Bounds |
  |---|---|---|---|
  | `hook_timeout_seconds` | 120 | 120 to 600 | seconds the agent waits for the editor hook |
  | `paths_per_call` | 512 | 512 or more | files of one call judged against the gates, in the translator and the engine |
  | `records_per_call` | 8 | 8 or more | record-checking writes of one MCP call judged |
  | `loose_strings_per_call` | 512 | 512 or more | other strings of one MCP call looked at as possible paths |
  | `input_depth` | 24 | 24 to 256 | nesting levels of one MCP call's input read |
  | `path_length` | 4096 | 4096 or more | characters of a string read as a path |
  | `string_length` | 65536 | 65536 or more | characters of a string looked into for other readings of a path |
  | `symlink_hops` | 40 | 40 or more | symbolic links followed resolving one path (more is read as a loop) |
  | `json_depth` | 128 | 128 to 1024 | nesting levels of a settings file read |
  | `mcp_line_bytes` | 1048576 | 1048576 to 67108864 | bytes of one request line `urzua mcp` reads (`SPEC-26`) |
  | `gate_walk_files` | 50000 | 50000 or more | files walked under the path-gate entries |

## Rule vocabulary

The words rules compare against are configuration (`MILE-233`, `ADR-101` amendment of 2026-11-15). Each
key's default is exactly the list compiled in before it, so a configuration that declares none reads
as before. A declared list **replaces** the default for a vocabulary a team in another language would
swap whole; it **adds** to the default only for a security floor, whose built-in values no declaration
removes. An empty list is a load error naming its key, never a silent no-op (`SPEC-1`): a replacing
list that is empty would turn the reading off without saying so (the rule's level is the switch for
that), and an adding list that is empty adds nothing. A blank value, a repeated one (compared without
case where matching ignores case), and a value that cannot work are load errors naming the key; an
unknown key is refused with the keys the place accepts, as everywhere in this file. Choices decided by
the builder on 2026-11-16, pending maintainer review.

| Key | Where | Default | Declared list |
|---|---|---|---|
| `implements_marker` | `embodiment.back-pointer-resolution` | `Implements:` | replaces; one word ending in `:` |
| `verifies_marker` | `embodiment.back-pointer-resolution` | `Verifies:` | replaces; one word ending in `:`, not the `implements_marker` |
| `comment_leaders` | `embodiment.back-pointer-resolution` | `<!--`, `///`, `//!`, `//`, `/*`, `--`, `#`, `;`, `*` | replaces; tried longest first at the start of a line |
| `trailing_comment_leaders` | `embodiment.back-pointer-resolution` | `<!--`, `//`, `/*`, `--`, `#` | replaces; open a comment after code, following whitespace |
| `closing_verbs` | `claim.status-agreement` | `closes`, `fixes`, `resolves` | replaces; words of letters or digits, compared without case |
| `trailers` | `claim.status-agreement` | none; no commit message is read | declares the trailer keys read as a claim on a `--base` run; letters, digits and hyphens, compared without case |
| `phrases` | a `y-statement` section shape | `in the context of`, `facing`, `we decided`, `to achieve`, `accepting` | replaces; compared without case or spacing |
| `statuses.placeholders` | a record type | `name`, `name(s)`, `yyyy-mm-dd`, `tbd`, `todo`, `(project lead)`, `(session author)` | replaces for that type; whole values, compared without case |
| `rejected_values` | `override.unreviewed` | none beyond the floor | adds to the floor of what is never a reviewer |
| `rejected_values` | the suppression type | none beyond the floor | adds to the floor of what never meets an `effective_requires` field or an `Expires` |
| `waiver_fields` | the suppression type | `{reason: Reason, owner: Owner}` | replaces each named field `urzua waive` writes a draft's reason and owner into |

The four back-pointer keys are declared on `embodiment.back-pointer-resolution` only, whatever its
level, and every rule and command that reads a back-pointer reads them from there:
`embodiment.back-pointer-decision-accepted`, `embodiment.locator-on-back-pointer-path`,
`boundary.published-path-reference`'s generated paths, the evidence `fix` and `reverify` compute, a
path-scoped read, and `code.dangling-bug-reference`'s leaders for an extension `code_comment_prefixes`
does not name. The marker's colon is required because the reading of the ids starts after it; the
`ignore_marker` checks compare against the declared markers. The `nnnn` reference heuristic of
`statuses.placeholders` (`ADR-NNNN`) is not a word list and stays. `waiver_fields` may not name a field
the matching grammar reads (`Rule`, `Scope`, `Expires`, `Variant`, `Key-path`, listed below) nor the same
field for both.

## Format invariants and security floors

`ADR-101`'s amendment of 2026-11-15 makes configuration own any value that shapes what a user or agent
sees or can do. A value is hard-coded only when it is one of two kinds, each listed here with its
reason; a hard-coded value missing from this section is a defect. Later changes add rows to these
tables rather than new sections.

**Format invariants** are fixed because other tools, or urzua's own later runs, depend on the exact
text. Configuring one would let two copies of urzua disagree about where a file is.

| Value | Where | Reason |
|---|---|---|
| `.urzua/cache/post-command.json`, `.urzua/cache/post-command-head`, `.urzua/cache/protected-hashes.json`, `.urzua/cache/post-command-said.json` | `harness/post_command.rs` | the post-command baselines and the reasons already told this session; the protected-path guardrail keeps `.urzua/cache` for the harness itself, so a configured location would be a baseline no gate protects from an agent's write |
| `.urzua/harness.lock` | `harness/lock.rs` | what `install`, `status`, `update`, `uninstall`, `doctor` and the session-start check read to find what was installed; moving it would orphan an installed harness |
| the pin marker `@sha256:` | `locator.rs` | every pinned locator in every record is written with it, and `fix`, `explain` and other copies of urzua read pins by it; another marker would read every existing pin as part of the path |
| the scaffold placeholder `<resolved by urzua new>` | `rules/scaffold_header.rs` | `urzua new` writes it and `header.scaffold-unresolved` finds it; the two must agree byte for byte, across versions of urzua that wrote and check the file |
| the override log's seven columns (`Date`, `Name`, `Record`, `Field`, `Rule`, `Reason`, `Reviewed-by`) | `rules/override_log.rs` | the editor hook writes the row and `override.unreviewed` reads it by position; a configured layout would let the hook of one version write rows another cannot read |
| the managed-block markers `<!-- urzua-harness:begin -->` and `<!-- urzua-harness:end -->` | `harness/block.rs` | `install`, `update` and `uninstall` find the block they own by them in files the user also edits; another marker would orphan an installed block |
| the waiver fields `Rule`, `Scope`, `Expires`, `Variant`, `Key-path` | `waiver.rs`, `commands/waive.rs` | the matching grammar reads them by name (`SPEC-10`): which finding a waiver covers and until when; a renamed field would make existing waivers cover nothing, or cover forever. `Reason` and `Owner` are configurable as `waiver_fields` |
| the date format `YYYY-MM-DD` | `urzua-io` `date.rs`, `new_record.rs` | every record's `Date`, `Expires` and revision-log date is written by one run and compared by another, and the staleness, expiry and grace rules do arithmetic on it; two formats would make two copies of urzua disagree about whether a waiver has expired |
| the claim ref namespace `refs/urzua/pr` | `commands/new_refs.rs`, `discovery.rs` | `new` writes the fetched pull-request heads under it and `identity.open-pr-collision` reads them back by it; a configured namespace would let the writer and the reader of one repository disagree, and a path outside it could overwrite a ref the user owns |
| the wording `reverify` writes and parses back: the row openings `Re-verified (attested by ` and `Pinned (attested by `, the labels `Evidence:`, `Drift acknowledged:` and `Reason:`, and the suffixes of a named locator | `reverify.rs` | a later run reads the row to know a claim was renewed, over which evidence and what drift was acknowledged (`embodiment.claim-renewal-unattested`); a row a person typed by hand is deliberately not read as one, so the text is the contract and another wording would orphan every existing row |

**Security floors** bound how much of an untrusted input urzua reads. Configuration may raise one but
never lower it: the built-in value is both the default and the minimum, and a lower value is a load
error naming the key and the floor. What lies beyond a floor is reported, never silently skipped.
A floor has no ceiling unless raising it far enough would bring back the failure it guards against;
three do, and a value above the ceiling is a load error naming it:
`harness.limits.input_depth` at most 256, because the translator's scan recurses once per level under
Python's default recursion limit of 1000; `harness.limits.json_depth` at most 1024, because the
settings parser, writer and drop recurse once per level and 1024 levels stay far inside a 2 MiB
thread stack (tested); `harness.limits.mcp_line_bytes` at most 67108864 (64 MiB), because a line up to
the cap is held in memory before it is answered. `harness.limits.hook_timeout_seconds` is a floor of
the same kind with a ceiling of 600: the agent host lets a call proceed when the hook outlives its
timeout and one record check can take more than ten seconds, so a wait shorter than the built-in 120
seconds would let edits pass unjudged.

| Value | Key | Reason |
|---|---|---|
| files judged per call | `harness.limits.paths_per_call` | each costs a search for the repositories that govern it; beyond it the call is not judged |
| record checks per MCP call | `harness.limits.records_per_call` | each is a full record check; beyond it the call is not judged |
| loose strings per MCP call | `harness.limits.loose_strings_per_call` | bounds the scan of a call's free text; beyond it the call is not judged |
| MCP input depth | `harness.limits.input_depth` | bounds the recursive scan; beyond it the call is not judged |
| path length | `harness.limits.path_length` | longer is not read as a path as written, only as what it normalises to |
| string length | `harness.limits.string_length` | bounds the other readings of one string kept for a refusal |
| symlink hops | `harness.limits.symlink_hops` | a chain longer than this is read as a loop and the path as unresolvable |
| settings file depth | `harness.limits.json_depth` | the parser, writer and drop recurse; deeper would overflow the stack |
| MCP request line | `harness.limits.mcp_line_bytes` | a longer line is refused with `-32600` without being held in memory |
| editor hook timeout | `harness.limits.hook_timeout_seconds` | a host that kills the hook first lets the call proceed (`SPEC-24`) |
| path-gate walk | `harness.limits.gate_walk_files` | a walk that stops at it reports it was truncated |

Two floors are word lists rather than numbers: configuration may add to them and never remove from them.

| Value | Key | Reason |
|---|---|---|
| values never a reviewer: blank, dashes, the compiled-in placeholder words, `pending` | `override.unreviewed`'s `rejected_values` adds | a reviewer cell a configuration could make `Present` with `TBD` would let an override pass as reviewed; a type's own `statuses.placeholders` does not lower it |
| values that never meet a suppression's `effective_requires` field or `Expires`: the compiled-in placeholder words and `pending` | the suppression type's `rejected_values` adds | a waiver a configuration could make effective with a `TBD` reason suppresses a finding nobody reviewed; an `Expires` that is not a real date already never takes effect |

## Who may accept a record: `authority`

A top-level `authority` names decider groups, the host evidence that may name one, and the gates by type
and status and by path (`ADR-89` section 4, `MILE-200`). It is read in two places, and what each can do is
stated here and claimed nowhere beyond it.

```yaml
authority:
  deciders:
    maintainers: {logins: [beauwilliams]}   # the host's logins; compared without case
  evidence: [pr-author]                     # pr-author | pr-approver, any of; pr-author when omitted
  decider_table: base                       # base | head | both; head when omitted
  waivable: never                           # never | base | any; any when omitted
  gates:
    - {type: adr, to: [Accepted, Rejected], by: maintainers}
    - {type: rfc, to: [Accepted, Rejected], by: maintainers}
    - {paths: [".claude", ".git-hooks", ".github/workflows", ".urzua/config.yaml"], by: maintainers}
```

- **`deciders`** maps a group name to `{logins: [...]}`. A group with no login, a bare login or a list of
  logins where a group belongs (a login in no group), and a key other than `logins` are load errors naming
  the group or login.
- **`evidence`** is the pull-request facts the host supplies, any one of which may name a decider:
  `pr-author` (the pull request's author) and `pr-approver` (a login whose approval is current for the head
  commit). The default is `pr-author`, never `pr-approver`: a host bars an author from approving their own
  pull request, so on a single-maintainer repository `pr-approver` could never be satisfied and no
  acceptance could merge. An empty list and an unknown kind are load errors.
- **`decider_table`** says which revision's table `diff.decider-required` reads (`ADR-89`, amendment of
  2026-11-09): `head` the checkout's, as before; `base` the configuration file at the `--base` merge base, so a
  pull request cannot add its author to a group, or remove a gate, in the change it asks to have approved;
  `both` judges each gated change under both tables, a gate in either applying. Undeclared is `head` (the
  rule is opt-in, no behaviour changes). The mode in force is the stricter of the head's and the base's
  declaration (`head` < `base` < `both`), so editing the key in a pull request does not loosen it. Under
  `base` and `both`, a base with no config file or no `authority` section is not trusted as "no gates": the
  head table is judged instead, the finding names "the head's table", and an `info` notice says why. A base
  whose configuration exists and cannot be read refuses the run, and one outside the repository is judged as it
  is (**Reading the base's configuration**, below). The base's `diff.decider-required`
  level and options and its `fail_on` are read too, and the stricter of the base's and the head's applies, so a
  pull request cannot switch the rule off, delete its entry, or lower it, and an `authority` the head dropped is
  still judged from the base. With no `--base` the head table is
  used and, under `base` or `both` with `--actors` given, an `info` notice says so (a plain local check prints none). `urzua init` proposes `base`, and `urzua
  doctor` warns (`authority-decider-table`) when gates are declared and the key is not. Any other value is a
  load error.
  Stale base: when the base revision has no `authority` (for example a branch made before the gates were introduced), the head table is judged; a pull request whose head `authority` names its own author as a decider then passes, because that is indistinguishable from the first introduction of `authority`. Branch protection that requires an up-to-date branch, or a merge queue, removes this route by making the base current. (accepted by the maintainer on 2026-11-09)
  **Reading the base's configuration** (`BUG-312`). The steps are taken in this order, and the first that applies ends
  them. "Refuses" is a `not-run` report, exit 2, that names the cause and what to do. "Untouched" means that
  every link, submodule pointer and file on the way to a file has the same mode and object id in the merge base's tree
  and the head's, and was not edited since. What changed is read from those trees, whatever the repository's settings
  say about showing it (`BUG-315`).
  1. *A relative path from a directory the change can have moved.* A place is moved when the merge base had a
     directory there, or a link or a submodule, and the change puts a link there, or another directory or submodule
     pointer. A base link that dangles, leaves the repository or enters a submodule counts; a link to a file, and a
     path the base did not have, do not. Refuses when the directory urzua runs in can be reached through a moved
     place: by the moved link itself, by a link that passes a moved place on its way (one it leaves again by a `..`
     included), or by further links that stand below it.
  2. *The merge base has the file.* The path is asked of the merge base's own tree and not of the checkout: links on the
     way to the repository are followed, and from its root on the path is taken as written, first with each `..` and
     link meaning what it means in that tree, then with each `..` taken off the text.
     - It can be read and loads: its `authority` is the base table. With no `authority` section the head table is
       judged alone.
     - It can be read and does not parse, or its `authority`, `fail_on` or `diff.decider-required` entry does not
       load: refuses when the head declares `base` or `both` or any gate, or when the base's text names `authority`.
       With neither, the head table is judged alone, so a repository that gates nothing can repair its own broken
       file. No other entry has to load.
     - It cannot be read (a link that leaves the repository, dangles or loops, a file in a submodule, text that is not
       UTF-8, an object git cannot give): judged as the file it is, as the head table, when it is untouched; refuses
       otherwise, whatever the head declares. Text that is not UTF-8 stops the run in either case.
  3. *A file outside the repository*, by its text and as the checkout walks it, with no link inside the repository on
     the way: judged as the caller's own copy, as the head table.
  4. *A relative path with nothing there at the merge base.* Refuses when the change moves a place on the way to the
     file, or any place when the way cannot be walked. A place moved elsewhere in the repository does not count.
  5. *The merge base's default `.urzua/config.yaml`*, when it declares `authority`, is judged beside the head's table
     (as `both`), so moving a configuration does not hide it. One that cannot be read at the merge base is
     read where it is when it is untouched, and refuses otherwise; refuses too when it cannot be read there.
  6. *The file the checkout's links lead to*, when the merge base has one there, is judged in the same way, beside the
     head's table; when it declares no `authority`, the head table is judged alone.
  7. *A link in the checkout decides what the path means*: refuses when a `..` in the path means another place by the
     checkout's links than by its text; when a link leads the path outside the repository, refuses if the head
     declares `base` or `both` or any gate, or if the path has no name in the repository by its text.
  8. *Nothing was found*: the merge base has no configuration, and the head table is judged alone.

  Steps 1 to 7 refuse only a `--base` run that judges by the table. A `--rules` selection without
  `diff.decider-required` and `status.decider-group-needed`, and a `--stdin-path` proposal, judge the head table with a
  warning notice instead. The notices of this list (an `info` one where the head table is judged alone under `base` or
  `both`, a warning for a file judged as it is and for a table that was not read) appear only when the head's
  configuration declares `authority` or enables `diff.decider-required`; without either, nothing is said.

  **What the caller has to guarantee**, since urzua can check none of it: that a file outside the repository holds the
  base branch's configuration; that nothing the change controls wrote it or chose the path given (a step that runs the
  change's code before the check, a path read from a file in the checkout, a path built from the working directory);
  and that urzua runs in the repository it is meant to. Give `--config` an absolute path, written out from the
  repository's root, and run urzua at that root: an absolute path does not help a run that starts in a subdirectory the
  change made lead to another repository. For a relative one, steps 1 and 4 do not see every way a change can move the caller: not a link
  inside a submodule that leads out of it, and not a working directory given with a `..` after a link, when the base has
  another configuration at the path; and not a subdirectory turned into a link out of the repository or into a
  submodule, where urzua finds another repository or none.
  A shallow checkout with no visible merge base stops earlier, as any `--base` run does, with the `git fetch`
  that fixes it.
- **`waivable`** says whether a waiver record may silence `diff.decider-required` (`ADR-89`, amendment of
  2026-11-09, gate waivers): `any` any active, effective waiver counts, as before (undeclared reads as `any`);
  `base` only a waiver the base revision holds unchanged counts, and one the pull request adds or edits is
  ignored for this rule with an `info` notice; `never` no waiver of the rule counts (both variants). The
  stricter of the head's and the base's applies (`any` < `base` < `never`), so editing the key in a pull
  request does not loosen it. Waivers of other rules are unaffected. `urzua init` proposes `never`, and `urzua
  doctor` warns (`authority-waivable`) when gates are declared and the key is not. Any other value is a load
  error. The configuration file is protected only if a gate lists `.urzua/config.yaml`; `urzua doctor` warns
  (`authority-config-gated`) when gates are declared and none does.
- **`gates`** is a list. `{type, to, by}` gates a move of a record of that type to one of those statuses;
  `{paths, by}` gates a change under those paths (a prefix or a glob, as in `diff.source-requires-record`);
  `{type, created, by}` gates a record of that type the pull request adds, or changes so it matches or while it
  matches, whose every field named in `created` holds a value one of its patterns matches (`ADR-113` item 3, `MILE-409`), for example
  `{type: waiver, created: {Rule: status.delivery-agreement, Scope: ["docs/bugs/**", "*"]}, by: maintainers}`.
  A pattern is the whole value, or a glob (`*`, `?`, `[`) matched against the whole value, `*` within one
  path component and `**` across them. So the pattern `*` is a glob matching any value without a `/`, not only
  a literal `*`, which gates more waivers than the literal would and never fewer. A field is read without case, and every header field of that name in
  any case is tried: the gate matches when any of them holds a matching value, so it sees the field a
  waiver's loader reads (the first of that name without case) and the exactly spelled one alike. A record
  the merge base holds (in place, or as a rename paired by `Stable-Id`) is gated whenever the head's copy
  matches, whether the base's did or not: an edit that moves it into a match, and an edit of one that
  already matched (extending a waiver's `Expires`, a reworded reason, a body or revision-log edit), alike.
  A base copy that cannot be read is treated as new. A record the pull request deletes is not gated:
  deleting a waiver brings its finding back. `diff.decider-required` reports, in an `info` notice per
  creation-gated type, how many new or changed records it examined, how many matched and how many were
  gated, as new, changed into a match or changed while matching. Only `diff.decider-required` reads a creation gate: the
  editor hook's `acceptance` guardrail reads gates by status and does not refuse a new record. A creation
  gate that names a field its type's closed field set does not declare, has no `type`, an empty `created`
  or an empty pattern list, or also names `to` or `paths`, is a load error naming `authority.gates[N]`.
  `by` names a declared group. A gate that names a type no record type declares, a status that type does not
  declare (or a type that declares no statuses), a group `deciders` does not declare, or that mixes the two
  forms, is a load error naming `authority.gates[N]`. For a type that declares no `statuses.values` the error
  names that key, `record_types.<type>.statuses.values`, and the statuses the type's records use with how many
  use each, or says that none states one; a record whose file or header could not be read is counted apart. It proposes none of them. A key that is present but empty is refused, not read
  as absent. A `paths` entry is read in the same canonical form as `published_paths` (a leading `./` and a
  trailing `/` dropped), so `./.agent` gates what `.agent` does; an entry that is absolute, has a `..`
  component or a backslash, or names no path (`.`), is a load error, since it could match nothing.
- **Locally, the edit tools are refused.** With the guardrail enabled under `harness.guardrails`
  (`acceptance` reads the gates by type and status, `protected-paths` the gates by path; an enabled
  guardrail with no gate of its kind is a load error), `urzua harness run edit` denies an `agent` actor's
  Write, Edit or MultiEdit that moves a record of a gated type to a gated status, compared with the copy on
  disk and, failing that, at `HEAD` (a record filed already at the status is a move; an edit that leaves
  the status where it was is not), or that writes a gated path. The deny is final: the override of
  `ADR-78` is not accepted for it, the output says so and nothing is written to the override log. A `human`
  actor is not affected, and neither is any route that does not go through the edit tools (a shell
  command is reported by the post-command check, not stopped). When the configuration does not load, the
  raw file still says what a denying guardrail protects: an agent's edit to the configuration, a gated
  path or a record in a gated type's directory is refused with the way out (a person edits outside the
  agent harness), unless the guardrail's `on_unjudged` is `allow` (for `protected-paths`, its default).
  So with `protected-paths` at its default, an agent's edit-tool write to the configuration, an
  `authority` path (`.github/workflows` included) or a file the harness keeps is not refused while
  `.urzua/config.yaml` fails to load; it is reported, and CI's gate, which fails closed, judges the change.
  A repository that wants that refusal sets `on_unjudged: deny` (an accepted risk, `BUG-289`).
- **In CI, the evidence is authorship.** `diff.decider-required` (`SPEC-2`), run with `--base` and
  `--actors FILE`, requires that one of the declared `evidence` kinds names a login in the gate's group for
  every gated move (judged against the merge base's copy) and every changed gated path. It proves who
  opened and approved the pull request, not who decided: **with a single maintainer, and agents acting
  under the maintainer's token, it cannot tell an agent from the maintainer.** Its option
  `require_evidence` (`false` by default) makes a gated change with no actors file an error instead of
  `info`: `true` on every `--base` run, `expected` (`MILE-375`) only on a run marked `--actors-expected`,
  which a pull-request run's caller passes and a merge-queue run, a local run and the pre-commit hook do
  not. Any other value is a load error. Enabling the rule with no `authority` is a load error.
- **Which group a move needs.** `status.decider-group-needed` (`SPEC-2`, `ADR-109`, `MILE-391`), on by
  default at `info`, reports every status move a status gate names with the gate's group and its logins
  in `detail`, read from a committed table: the merge base's under `--base`, the commit `--at` names under
  `--stdin-path`, and `HEAD`'s under `--stdin-path` with no `--at`, never the change's own. It never judges
  who approved and never blocks; `diff.decider-required` is unchanged beside it. Its JSON shape is in
  `docs/reference/check.md`.
- **The actors file** is JSON the caller supplies and `check` never fetches: `{"schema": 1, "pr_author":
  LOGIN, "approvers": [LOGIN, ...]}`. The gate action writes it from the GitHub API, listing only the
  approvals given on the head commit, so an approval before a later push is not counted. A file that is
  unreadable, is not JSON or has another `schema` is a could-not-run (exit 2); `--actors` with the rule off,
  filtered out by `--rules`, or without `--base` is reported as a warning notice and not ignored; with
  `--stdin-path` it is refused.
- **Accepted risk.** The maintainer decided on 2026-11-05 to document and accept these routes past the
  guardrail: a Bash command that writes the status; editing the guardrail itself by shell or through a
  settings file the install does not read, and `git commit --no-verify`; a pull request that changes its
  own workflow; an agent acting as the maintainer. The required status check, branch protection and any
  `CODEOWNERS` file are the host's settings, which the engine can neither read nor verify: `urzua doctor`
  says so and does not claim them, and names a distinct agent identity with `CODEOWNERS` on the protected
  paths as a future option and not as configured.

## Git hooks: `hooks`

A top-level `hooks` key names what the git hooks `urzua hooks install` wires run (`ADR-71`, amendment of
2026-11-16; `MILE-220`; `SPEC-15`). Each hook is the urzua arguments it runs, written as a list, or a map with
`command` (those arguments) and `managed`, or the word `off`:

```yaml
hooks:
  pre-commit: [check, --base, HEAD]   # the default
  pre-push: {command: [check], managed: block}   # the same as [check], the default
  # pre-push: off                     # or: the repository wires no pre-push hook
  verify_timeout_seconds: 600         # the default
  path: .git-hooks                    # absent by default
  print_success: false                # the default
```

- **`path`** names the directory, relative to the repository root, the hooks are committed in. git's
  `core.hooksPath` is set per clone, so a fresh clone runs none of them until it is pointed there: `urzua hooks
  install` sets this clone's local `core.hooksPath` to `path` (with `--dry-run`, reports `would-point` and writes
  nothing); the report notes that the relative value is shared by every worktree of the clone. Every guard, on every run of `install` (the clone already pointed or not), for the
  directory and for each hook file git would run from it, declared or not, runs before anything is written; on a
  refusal neither `core.hooksPath` nor any file changes. It refuses when `core.hooksPath` is already set to something
  else (naming the value, its scope and the file that sets it), when `path` resolves through a symlink outside the
  working tree or into the git directory or git would read the value as another place, when any entry there, whatever
  its name (git runs every hook name it knows from the directory), is a symlink whose target lies outside the working
  tree or in the git directory at any hop of its chain, resolved as the kernel resolves it (a `..` after a linked directory is taken from where that link went), a dangling one included (a chain longer than 40 links, or a loop, is refused as unresolvable), and when a hook it must write cannot be
  written (for a directory not yet created, its nearest existing ancestor is probed). Pointing alone, with every hook
  declared, needs no write.
  While the clone is not pointed at `path`, `doctor`, `urzua hooks status` and the session-start check report every
  hook `not-pointed`, naming the directory. A next action is offered only when running it would succeed:
  `urzua hooks install` when it would; none when another value is set (urzua never changes a value it did not set;
  the message names its scope and origin and that a person can choose `git config --local core.hooksPath <path>`)
  or when `install` would refuse (the message names why). A directory that resolves outside the working tree or into
  the git directory is `unsafe-dir`, and a hook file that is such a symlink is `unsafe-hook`; when the clone is
  already pointed there, the message says git runs hooks from there and the next action is `urzua hooks uninstall`
  when that would unset the value.
  `urzua hooks uninstall` leaves the files in `path` as they are (`left`) and unsets `core.hooksPath` only when it
  equals `path` and is set in the repository's own configuration file (a value from an included file or another
  scope is named and left).
  `path` is relative; each `/`-separated part is non-empty, is not `.` or `..`, contains no backslash, colon or
  control character, and is not `.git` compared case-insensitively, nor a name Windows or HFS+ read as `.git`
  (trailing dots or spaces, `GIT~1`, ignorable zero-width characters); the first part does not begin with `~`.
  Nothing is normalised: `./x`, `a//b` and an absolute path are rejected. Anything else is a load error naming
  `hooks.path`.
- **`print_success`** makes `urzua hooks run` print the check's own report, one JSON object on one line of stderr, when
  nothing blocks. Default `false`: a clean run prints nothing and exits 0. A refusal prints its report whatever it is.
  Both print the compact form (`SPEC-2`, "The compact form"), whatever `check.form` says; a hook whose own arguments
  name a form, such as `pre-commit: [check, --base, HEAD, --form, full]`, prints that form, still on one line.

- **`verify_timeout_seconds`** is how long `urzua hooks verify --run` lets one hook run before it stops the hook and
  everything it started and reports it `timed_out` (`SPEC-15`). At least 1; default 600, enough for a pre-push hook
  that builds.

- **`off`** (`pre-push: off`, the same as `{managed: off}`) declares that the repository does not wire that hook, for
  either hook. `doctor`, `urzua hooks status` and the session-start check report it `ok` with the state `off` and
  never warn that it is missing, so a repository that wires only pre-commit gets no pre-push warning; `urzua hooks
  install` writes nothing for it (item state `off`, also left out of the pre-commit framework stanza) and `urzua
  hooks verify --run` does not run it and says it is off; `urzua hooks run <hook>` prints
  `<hook> is declared off (hooks.<hook>: off); nothing was checked` on stderr and exits 0, so an invocation is never a
  silent no-op. An off hook that also names a `command` is a load error, and any other bare word is one too. An absent
  key is not `off`: it takes the default above.

- **`managed`** is `block` (the default: `urzua hooks install` writes and maintains a marked block at the top of the
  hook), `declared` or `off`. `declared` means the repository maintains the hook file itself and asserts that the file runs urzua. `install` then
  writes nothing to that hook, and `doctor`, `urzua hooks status` and the session-start check report it `ok`
  (`declared`) while the file exists, is executable and mentions urzua, and warn (`declared-missing`,
  `declared-not-executable`, `declared-no-call`) when the declaration is plainly false. A declared hook missing
  while `core.hooksPath` is unset names `hooks.path`, not the clone's own hooks directory, as the place for it.
  `urzua hooks install` reports a declared hook it finds missing, not executable or without a call as `status` does,
  and exits 1 with `drift`, with or without `hooks.path`. The declaration is an
  assertion by the repository, not something urzua reads from the hook: that is why `.urzua/config.yaml` is a
  protected path in a gated repository, and `urzua hooks verify --run` is how to check it (`SPEC-15`).

- **Absent means the defaults above**, and any key left out takes its default. `pre-commit` checks the records
  changed since `HEAD`, staged or not, with the diff rules; `pre-push` checks the whole tree, as CI does.
- **Only a read-only check.** Each list starts with `check` followed by its flags,
  except `--config`, `--stdin-path` and `--actors`, which make it read another file whose contents an error could
  print. The flags that narrow or widen what is checked (paths, `--base`, `--rules`, `--fail-on`) are allowed, and so
  can weaken the hook, which is why `.urzua/config.yaml` is a protected path in a repository that gates it.
  Any other subcommand is a load error (exit 2) naming the key: `fix --apply` or `harness install` would write files,
  `refs` would reach the network and `hooks run` would call the hook again, on every commit. `check --base HEAD` took
  about 9 seconds with a release build on this repository; a cheaper check (for example `[check, docs/adr]`) can be
  named.
- **What a hook does when urzua is not found, is a release without `hooks run`, or the check cannot run is not
  configurable.** It prints the agent CLI contract's `not-run` report, one JSON object on stderr saying urzua did not
  run, the records were NOT checked and CI will check them, and lets the commit or push through (`ADR-114` item 1). A
  blocking finding always blocks. No key, flag or environment variable changes this (`ADR-107` item 2, the contract's
  RFC-9 section 4). The key `hooks` once took for it is gone, so a configuration that still names it is refused as the
  unknown key it now is.
- **Any other key under `hooks` is a load error** (exit 2).

## Editor hook blocking: `block_on`

A top-level `block_on` sets which errors the editor hook blocks on (`ADR-78`, amendment of 2026-11-05;
`MILE-195`), one of two values:

```yaml
block_on: introduced   # the default
```

- **`introduced`** blocks only on an unwaived error the edit introduces: one the record as it is on disk
  does not already report with the same rule and message. An error already on disk is listed, not blocked.
- **`all`** blocks on any unwaived error in the proposed content of the edited record, whether or not
  the record already had it. The hook then skips its second, on-disk `check` run, and lists nothing as
  already failing. The named override and the `override_log` work the same under both values.
- **Absent means `introduced`.** A configuration that does not declare the key behaves exactly as it did
  before the key existed, and `introduced` written out is byte-identical in the hook's output.
- **Any other value is a load error** (exit 2) naming the key and the value, never a silent default. The
  hook reads the key itself, from the top-level `block_on:` line, as it does `override_log`; a value it
  does not recognise gives the verdict `allow-unjudged` with a message naming the value (`SPEC-8`).
- The engine reads no other meaning from the key: `urzua check` and `check --stdin-path` report the same
  findings under both values, and the Claude Code adapter passes the hook's verdict through unchanged.
  This repository declares `introduced` (`ADR-78` amendment, item 3).

## Untracked records: `discovery`

A top-level `discovery` sets which files discovery reads beyond the ones git tracks (`ADR-92`, `MILE-206`):

```yaml
discovery:
  include_untracked: false   # the default
```

- **`include_untracked: true`** makes discovery include untracked, non-ignored files directly in a
  declared record directory (`dir` or any `extra_dirs` of a type) that the type owns, under the same
  filename rules the loader applies (`.md`, not an `exclude_files` entry, not underscore-prefixed). It is
  the choice of a repository that wants a record read before it is staged: a malformed draft is found
  before `git add`, and `files_examined` and `scope.untracked_included` count it. The price is that a
  scratch file in a record directory that looks like a record is governed: the author moves it, ignores
  it or finishes it. A file outside every declared directory is never included, and git's own rules
  (`.gitignore`, `.git/info/exclude`, the global excludes) decide what is ignored. This repository sets it.
- **`false`**, the default and what an absent key means, keeps the tracked-only corpus (`ADR-56`). A plain
  `check` then names the untracked records it skipped in an info notice (`SPEC-2`).
- Structured, not a string: the value is a boolean. An unknown key under `discovery`, or a value that is
  not a boolean, is a load error (exit 2), as for any other configuration object.
- It lives in committed configuration, not on the command line, so every checkout and CI agree on the
  corpus. Two checkouts of one commit with different untracked files still disagree on `files_examined`,
  as they already do for staged files.

## What an export adds: `export`

```yaml
export:
  link_prefix: "https://example.org/blob/main/"
```

`link_prefix` is optional. When declared, each record `urzua export --format json` returns carries a `link`: the
prefix followed by the record's repository-relative path with `/` separators, percent-encoded (so a file name holding `#`,
`?`, `%` or a space cannot change what the address names). The prefix is `https://` or `http://` and a host, or a path
starting with a single `/`, in URL-safe characters only: `//`, a quote, an angle bracket, a backslash, whitespace and a control
character are a load error (`export: ...`), since the value is written into a page's attributes. Absent,
no record carries a `link`. The engine fetches nothing from it. `urzua board` does not render it.

## Numbering against open pull requests: `new`

A top-level `new` sets whether `urzua new` fetches pull-request head refs before numbering a record, so it skips
the numbers open pull requests already took (`ADR-93`, `MILE-89`; the mechanism is in `SPEC-12`):

```yaml
new:
  check_open_prs: false                    # the default; true makes new fetch and scan
  pull_ref_patterns: ["refs/pull/*/head"]  # the default, GitHub's layout
  remote: origin                           # the default
  fetch_timeout_seconds: 30                # the default
  lock_timeout_seconds: 10                 # the default
  stale_lock_seconds: 5                    # the default
```

- **`check_open_prs: true`** is the first network step outside `refs refresh`, so it is opt-in: absent or
  `false`, `new` touches no remote and behaves as before. With it, `new` fetches, takes a lock and also reads
  the trees of the repository's other worktrees. A later command that wants the network needs its own opt-in.
- **`pull_ref_patterns`** is a non-empty list of ref patterns, each starting `refs/` and holding exactly one
  `*`, which stands for the pull request number. A repository on another host names its own (GitLab's is
  `refs/merge-requests/*/head`). Each pattern is fetched into its own namespace, `refs/urzua/pr/<segment>/*`.
- **`remote`** is a remote's name; a value that is empty, holds whitespace or starts with `-` is refused.
- **`fetch_timeout_seconds`**, **`lock_timeout_seconds`** and **`stale_lock_seconds`** are whole seconds, at least 1.
  `stale_lock_seconds` is the age at which a waiting `new` (or `waive --from-report`) takes one of two files as
  left behind: the numbering lock `urzua-new.lock` while it holds no process id (a holder creates it and then
  writes its pid, so a young empty lock is waited for), and the reaper guard `urzua-new.lock.reap` that a waiter
  takes while it removes a dead holder's lock (a guard older than this is a crashed reaper's and is removed). A
  lock whose pid is written is judged by whether that process is alive, not by its age. A value smaller than the
  time a live holder needs to write its pid, or a live reaper needs to remove a lock, lets a second run remove a
  lock or guard the first still holds, so two runs can take the same number; a larger value only makes a waiter
  wait longer, up to `lock_timeout_seconds`, behind an empty lock or a guard a crash left.
- **Load errors** (exit 2), never a silent default: an unknown key under `new`, a `check_open_prs` that is not a
  boolean, an empty `pull_ref_patterns` or an entry that is not a pattern as above, a `remote` as above, and a
  timeout of 0.
- **`identity.open-pr-collision`** (`SPEC-2`) is the opt-in `check` rule that reads the refs this fetches; it
  takes no option of its own and is a warning at its default level.

## The form of the check report: `check`

```yaml
check:
  form: compact   # full | compact; the default is full
```

`form` is the form of the report `urzua check` prints (`MILE-321`; the shape is in `SPEC-2`, "The compact form").
`--form` overrides it for one run, as `--fail-on` does `fail_on`. It changes what is printed and never what is judged
or the exit code. An unknown key under `check` and any other value of `form` are load errors (exit 2).

## Authoring values: `waive` and `migrate`

`MILE-234` moves the values `urzua waive --from-report` and `urzua migrate filenames` carried in code into
configuration; each default is the value they had, so a configuration that declares none behaves as before (tested).

```yaml
waive:
  title_max_chars: 100        # the default (1 to 200): a draft's title is cut here before its file name is built
  retakes: 5                  # the default: how often a run takes a number again after another file claimed it
  findings_heading: Findings  # the default: the heading over the findings in a draft's body
migrate:
  max_scanned_bytes: 2097152  # the default (2 MiB): a larger file is not read for citations of a renamed record, and is listed
```

- **`title_max_chars`** is a whole number from 1 to 200. A title is cut to it and then reduced to ASCII letters,
  digits and hyphens, one byte each, so the file name is the prefix, the number, two hyphens, `.md` and at most that
  many bytes; 200 leaves 55 of the 255 bytes a file name may hold on common file systems for the rest. For the
  default `PREFIX-N-slug.md` name that is enough for a type prefix of 40 bytes or less, since the number (up to 10
  digits), two hyphens and `.md` take 15 of the 55; a longer prefix can still overflow at the write, and a declared
  `identity` pattern is not covered. The ceiling is conservative, not a guarantee for every prefix. A larger value
  is refused at load, with an error that names the bound, so a run does not number its drafts and only then
  fail at the write.
- **`max_scanned_bytes`** is a whole number, at least 1. It is not a security floor (see Format invariants and
  security floors): the floors bound input an agent hook reads before it judges an edit, where a lower value
  would let edits pass unjudged. This bound only chooses which of the repository's own tracked files
  `migrate filenames` searches for citations of a record it renames, a command a person runs that lists every
  citation it will rewrite before `--apply` writes anything. A lower value searches fewer files. It is not a floor because it only limits which files a command a person
  runs searches, and what it skips is reported, never silent: a file above it is not read, so a citation in it is
  neither rewritten nor listed under `unrewritten`, and the report lists the file under `unscanned` with a notice
  (`SPEC-14`).
- **`retakes`** is a whole number: how many times a run takes a number again after another file claimed the one it
  had picked. 0 takes none, so a lost race stops the run at once with the file's "already exists" error and the
  drafts not yet written stay `written: false`; the default 5 is the value the run had.
- **`findings_heading`** is one non-empty line; the draft writes it as a second-level heading.
- **Load errors** (exit 2), never a silent default: an unknown key under `waive` or `migrate`, a value that is not a
  whole number, a `title_max_chars` outside 1 to 200, a `max_scanned_bytes` of 0, and a `findings_heading` that is empty or holds a line break.

## Attestation identity: `attestation`

A top-level `attestation` sets where `urzua fix --apply` and `urzua fix --rebaseline --apply` take the
identity they attest under (`ADR-89` section 5, `MILE-201`):

```yaml
attestation:
  identity: gh-verified   # gh-verified | asserted; the default
  require_verified: false # the default
  reason:                 # the least a --reason must hold
    min_words: 3          # the default: runs holding a letter or digit
    min_chars: 12         # the default: characters of the trimmed reason
```

- **`gh-verified`** (the default, and what an absent key means) keeps the order `RFC-2` and `MILE-66` set: a
  verified `gh` login wins over `--by`, which wins over `git config user.name`. A `--by` the login replaced
  is named in the report (`identity.replaced_by`, and the `identity` notice) and never silently dropped.
  With `require_verified: true` a command that writes an attestation does not run when `gh` cannot verify
  (`not-run`, exit 2, nothing written): it does not fall back to `--by` or the git configuration.
- **`asserted`** takes `--by` as given, for a repository whose agents attest on behalf of a named person with
  no `gh` session. It reverses the verified-beats-typed order of `RFC-2` and `MILE-66`, so it is opt-in,
  never the default, and the row says `asserted`. The login `gh` verified, when it answers, is recorded
  beside the name (`identity.verified_login`, and in the row), not instead of it. With no `--by` the git
  configuration is the name (source `git-config`). `MILE-18` is the longer-term identity binding.
- **The source and the actor kind are recorded in every tool-authored revision row** (`SPEC-8`). The source
  is `gh-verified`, `asserted` or `git-config`; the actor kind is `agent`, `human` or `unspecified`, from
  `fix --actor agent|human`. The actor kind is the caller's claim, not proof, with the standing of `--by`: a
  verified login names the account whose token ran the command, not whether a person or an agent held it
  (`RFC-2`, `BUG-16`).
- **`reason`** sets the least an attestation's `--reason` must hold, for `fix --rebaseline --apply` and
  `reverify --apply`: a reason with fewer than `min_words` words or `min_chars` characters is refused (exit 2,
  nothing written). Either key may be left out and takes its default; an unknown key under `reason` is a load
  error. Absent, the defaults apply, so `x`, `ok` or `r` is refused.
- **Load errors** (exit 2), never a silent default: an `identity` value other than `gh-verified` and
  `asserted` (the message names both), an unknown key under `attestation`, and `require_verified: true` with
  `identity: asserted`, which verifies nothing to require.
- **Absent means today's behaviour.** A configuration that does not declare the key resolves identity as
  before; only the row text and the report gain the source and the actor kind.

## Diff rule path options

`diff.source-requires-record` (`source_paths`, `exclude_paths`) and `diff.source-and-records-mixed`
(`application_paths`, `exclude_paths`) take path entries that are either a **prefix** or a **glob**
(`MILE-158`). An entry with none of `*`, `?` or `[` is a prefix, compared by whole path component
exactly as before, so a prefix-only configuration is unchanged. A glob is anchored to the whole
repository-relative path with forward slashes:

- `*` matches within one path component, `**` across components (`**/` also matches no directory),
  `?` one character other than `/`, `[abc]` and `[!abc]` a character class.
- A glob matches the path itself and anything below it, so `rust/crates/*/tests` covers every file
  in each crate's `tests` directory, as a prefix would.
- `exclude_paths` removes matching paths from the rule's source set. A changed path under a source
  entry that an exclusion also matches is not a trigger. It stays in the rule's population as
  eligible and unexamined, so a test-only diff shows what was set aside, without
  `config.scope-matches-nothing` reading a deliberate exclusion as an unreachable configuration.

```yaml
rules:
  diff.source-requires-record:
    level: error
    source_paths: ["rust/crates"]
    exclude_paths: ["rust/crates/*/tests", "**/*.test.*"]
```

A glob that cannot compile (an unclosed `[`) is refused at load. `back_pointer_paths` stays a
prefix list: a `*` in it is a literal character. `published_paths` and a boundary's `paths` and
`exclude` take the same prefix-or-glob entries (see "Boundaries").

## Boundaries

`boundary.published-path-reference` reads **declared boundaries** (`RFC-11` sections 1 to 3,
`ADR-80`, `MILE-125`): paths that publish beyond the corpus, each with a kind, a reason and a
severity. A boundary is a declared fact, and the prohibitions follow from its kind.

```yaml
rules:
  boundary.published-path-reference:
    level: error                # enables the rule; each boundary's severity sets its findings' level
    ignore_marker: "record-id-ok"   # optional; declared, never compiled in
    boundaries:
      - paths: ["packages/*/src"]     # prefixes or globs (MILE-158)
        kind: published               # published | vendored | generated
        reason: "Published to the registry."   # required, non-blank
        severity: error               # error | warn
        exclude: ["packages/*/src/fixtures"]   # optional, the violation check only
    published_paths: ["pkg/sdk"]      # the compatible form, still supported
```

- **`paths`** (required, non-empty), **`kind`**, **`reason`** and **`severity`** are required. Any
  other `kind`, a blank `reason`, a `severity` other than `error`, `warn` or `info`, or a path that is
  absolute, contains `..` or a backslash, or is an invalid glob is refused at load.
- **A boundary's `severity` is the level of every finding it produces.** The rule's `level` only
  enables the rule: `level: warn` over a boundary declaring `error` reports errors, and
  `level: error` over a boundary declaring `warn` reports warnings. A rule set to `info` caps every
  boundary at `info`, and a boundary may declare `severity: info` under any rule level.
- **`published`:** a record identifier inside it is a violation. Any identifier carrying a declared
  type prefix counts, in prose as well as in a marker, resolvable or not.
- **`generated`:** a back-pointer inside it (an `Implements:` or `Verifies:` comment citing a
  record) is reported, because a human-authored marker there is overwritten. A plain record
  identifier is not reported.
- **`vendored`:** declared, with no prohibition. A file only a vendored boundary covers is counted
  eligible and unexamined.
- **`published_paths` is read as a published boundary** with no reason required and the rule's
  `level` as its severity. It is not deprecated; when both forms are declared both apply. The rule
  needs at least one boundary or one `published_paths` entry to load.
- **Violation and evidence are separate matchers.** The boundary check reads any record
  identifier; the evidence collector keeps its narrow `Implements:` / `Verifies:` reader and skips
  every file under a `published` boundary's `paths`, whether or not the file is also excluded. A
  marker inside a published path is therefore never evidence, and prose citing a record is never
  evidence anywhere. The skip applies only while the boundary rule is enabled.
- **Exceptions are declared, at the width of the thing excused.** A boundary's `exclude` entries
  (prefixes or globs) remove paths from that boundary's violation check only; the excluded files
  stay in the population as eligible and unexamined, not out of scope, so
  `config.scope-matches-nothing` does not read a deliberate exclusion as an unreachable boundary. The declared `ignore_marker` text excuses the single line it appears
  on and no other. The engine compiles in no marker. A back-pointer rule's marker (`embodiment.back-pointer-resolution`, `embodiment.back-pointer-decision-accepted`) is refused at load when it would sit on every back-pointer line: fewer than 3 non-whitespace characters, no letter or digit (`//`, `#`), part of a back-pointer keyword (`Implements:`, `Verifies:`), or part of a declared record id head (`ADR-` for a type with prefix `ADR`), or padding around those: a marker that leaves fewer than 3 letters or digits after the back-pointer keywords (`Implements:`, `Verifies:`), the declared id heads (`ADR-`, or the bare prefix, when they do not start a record id such as `ADR-1`), comment leaders and punctuation are removed (`// Implements:`, `# Verifies:`, `-- Implements: ADR`, `// ADR-`). The keywords and id heads are removed whatever their case, so `implements:`, `IMPLEMENTS: ADR` and `adr` alone are refused as `Implements:`, `Implements: ADR` and `ADR` are. A fragment of a keyword run into an id head (`ements: ADR-`) and a marker that is a record id (`ADR-1`) or the tail of an id head followed by a number (`DR-1`, `R-12`, `-3`, `5`), each of which would excuse `ADR-10` to `ADR-19` as well, are refused too. `example-only`, `urzua:allow` or `Implements: ADR-1` load.
- **Nothing declared may match nothing silently.** Each of these is a finding at the boundary's
  severity: a `paths` entry covering no tracked file that is not excluded, an `exclude` entry
  matching no tracked file inside its own boundary, and an `ignore_marker` use on a line where
  it suppresses nothing. The uncovered `paths` entry carries an `edit-config` `set` action with no value, naming the entry, so a person picks the corrected path and coverage is never shrunk; the unused `exclude` entry carries an `edit-config` `remove` action naming it.

## The decision gate

`diff.source-requires-record` is opt-in, and by default asks only that some governed record changed
beside the source. Three further options (`MILE-133`) make it the decision gate: a change to
declared source paths must also change a decision at a decided status, a record linking one, or a
fix record. The gate is off unless `decision_types` is declared.

```yaml
rules:
  diff.source-requires-record:
    level: error
    source_paths: ["rust/crates"]
    decision_types:            # type -> the statuses at which one counts as decided
      adr: ["Accepted"]
      spec: ["Accepted", "Shipped"]
    fix_types: ["bug"]         # a record of one of these types exempts the change
    link_fields: ["Implements"]  # a changed record whose field names a decided decision
```

- `decision_types` maps a declared record type to a non-empty list of its statuses. The diff is
  released by a changed record of that type at one of them, judged by the record's own `Status`
  (the type's `Status` role field) in the working tree.
- `link_fields` names pointer or narrative fields. A changed record, of any type, whose field names a
  record of a `decision_types` type at a decided status releases the diff, so a milestone that
  `Implements` an Accepted ADR does. A reference that resolves to no record, or to a decision still at
  an undecided status, releases nothing.
- `fix_types` names record types whose changed records release the diff, so a mechanical fix lands
  with only a bug record (`AGENTS.md`).
- A changed decision still at an undecided status does not release the diff and is named in the
  finding. A deleted record, which has no status to read, satisfies nothing.
- With the gate declared, a changed record that is none of the three no longer releases the rule.
  The population and `exclude_paths` behave as without it.

A declaration that could never apply is refused at load (exit 2) rather than leaving the gate quietly
open: `fix_types` or `link_fields` without `decision_types`; a type that is not declared; a status
a type's `statuses.values` does not list; an empty list; a type named in both `decision_types` and
`fix_types`; a `link_fields` entry that is not a pointer or narrative field of any type; and any of
the three on a rule that does not take them.

### Decided records keep their body (`MILE-350`, `MILE-88`)

The opt-in rule `section.decided-body-changed` reports a change to the body of a record that was decided at
the merge base, so a decision is amended and never rewritten. It is declared under `rules:` and judged only
on a `--base` run:

```yaml
rules:
  section.decided-body-changed:
    level: error
    decision_types:                # type -> the statuses at which one is decided
      adr: [Accepted, Rejected, Superseded, Retired]
    appendable_sections:           # `##` headings that may be added whole to a decided record
      - '^Amendment \(\d{4}-\d{2}-\d{2}[,)]'
```

- `decision_types` is the option `diff.source-requires-record` reads, with the same checks: each key a declared
  type, each status one the type's `statuses.values` lists, no empty list. The rule is judged on the status
  the merge base's copy holds, so the pull request that accepts a record is not judged against the record it
  accepts.
- `appendable_sections` is required: a non-empty list of regular expressions matched against the text of a
  `##` heading. A section whose heading matches may be added whole at any section boundary, between or after the
  existing sections. A pattern is case-sensitive and unanchored unless it starts with `^`. A repository that lets
  nothing be added lists a pattern that matches nothing. An entry that does not compile is a load error.
- The type's declared `revision_log` is the one place rows may be added: rows appended to the end of the log
  are not a change; a changed or removed row, and a row added before the end, are.
- Text is compared as words, so re-wrapping, re-padding a table cell and re-drawing a table separator are not
  changes, and neither is a `*` or `+` bullet written `-`. Leading `>` blockquote marks are ignored; emphasis marks, numbered-list numbers and heading levels are
  compared as written. Header fields are left to the rules that judge them.
- The merge base's copy is read as the type declares its header (`header_shape`, or `fields: {from: prefix-lines}`), so the status is read correctly at the base and only the body is compared.
- Text above the header (a title before prefix-lines fields) and between the header and the first section is compared too. If the revision log sits at the end of the last section with no heading of its own, an amendment must go after the log: one placed before it splits that section and is reported.
- One finding per record, on the first changed line of the current copy. A record renamed in the diff is compared with
  its copy under the old name. A record new in the diff, or not decided at the merge base,
  is counted eligible and unexamined; a run with no `--base` is `not-applicable`.
- Enabled with no `decision_types`, the rule is a load error: it would examine nothing.

Choices approved by the maintainer on 2026-11-20, said in the orchestrating agent session ("happy with builer choice"): the status is read at the merge base, a section matching `appendable_sections` may be added whole at any section boundary (an amendment sits after the decision it amends, not only at the end of the file), and the options are named `decision_types` and `appendable_sections`.

### Amendments are dated (`MILE-88`)

The opt-in rule `section.amendment-dated` reports, on the file as it stands, a decided record whose amendment
section is not dated in the form the repository declares. It needs no `--base`, so it also finds an undated
amendment already in the corpus, which `section.decided-body-changed` (it judges what a diff changes) does not:

```yaml
rules:
  section.amendment-dated:
    level: error
    decision_types: {adr: [Accepted, Rejected, Superseded, Retired]}
    amendment_marker: ['^Amendment\b']     # a `##` heading that matches is an amendment
    appendable_sections:                  # the dated forms an amendment heading may take
      - '^Amendment \(\d{4}-\d{2}-\d{2}[,)]'
```

- `decision_types` is read as for `section.decided-body-changed`, against the record's current status; a record
  not at a decided status is counted eligible and unexamined. Enabled with no `decision_types` it is a load error.
- `amendment_marker` and `appendable_sections` are required lists of regular expressions matched against the text
  of a `##` heading, case-sensitive and unanchored unless they start with `^`; an entry that does not compile is
  a load error. A heading that matches a marker and no `appendable_sections` entry is one error on its line.
- The shape of the heading is judged, never whether the date is the day the amendment was written.
- The rule's population carries `matched_headings`, the number of headings in the examined records that matched
  `amendment_marker`, including `0`. A run that examined decided records and matched none adds one warning notice, so a
  marker that matches nothing is not read as a corpus with no amendment.

## Relation pairs

A top-level `relation_pairs` list declares pairs of inverse relation fields (`RFC-47`, `MILE-122`).
Each entry:

```yaml
relation_pairs:
  - name: resolution          # unique, non-blank
    forward: "Resolves"       # this record -> the record it resolves
    inverse: "Resolved-by"    # the resolved record -> this one
    reciprocity: required     # required | none
    cross_type: true          # optional, default true
    acyclic: false            # optional (MILE-27), default false
    types: [rfc]              # optional (MILE-155), default: every type declaring a side
    target_types: [adr]       # optional (MILE-259), default: any type
    provisional:              # optional (MILE-154)
      statuses: [Draft]       # claimant statuses at which an unechoed claim is provisional
      level: warn             # warn (default) | error
      acknowledged_by: "Amended-by-pending"   # optional (MILE-163), a field on the peer
```

A claim `A.forward = B` is echoed by `B.inverse = A`, and `A.inverse = B` by `B.forward = A`.
Direction is the field name, so two records each claiming the `forward` side do not satisfy each
other. `relation.pair-reciprocity` checks `reciprocity: required` pairs; `relation.cross-type-disallowed`
reports a claim whose target is another record type in a `cross_type: false` pair, which the
reciprocity rule excludes (counted out of scope) rather than skipping silently.

**Target types (`MILE-259`).** `target_types` lists the record types the pair's `forward` field may name; the
`inverse` field is not constrained by it. A `pointer_fields` entry declares the same for a plain pointer field by
taking the map form `{name: Parent, targets: [epic]}` in place of the bare name; the bare name and the map form mix
freely in one list, and every other reader of `pointer_fields` sees only the names. `pointer.target-type` (`SPEC-2`)
reports a reference that resolves to a record of a type outside the list, naming the field, the target, its type and
the allowed types; each element of a list-valued field is judged, and a reference that names no record is
`pointer.resolution`'s alone. A field constrained both ways must satisfy both. Load errors: a listed type that is not
a configured record type, an empty list, a type listed twice, `targets` on any key other than `pointer_fields`, and
a `cross_type: false` pair whose `target_types` names a type that does not carry its forward field (such a claim could
never be made without a finding). A declared target list is the more specific statement: a claim whose target is
outside it is reported by `pointer.target-type` only, not also by `relation.cross-type-disallowed`, unless
`pointer.target-type` is declared `off`. A configuration that declares no target types behaves as before.
`urzua graph` lists the claims of every declared relation pair as `pointer` edges, alongside `pointer_fields` and
`narrative_fields`.

**Containment: `part_of`.** A reference with a declared target type does not by itself mean "is part of", so
containment is declared. A `pointer_fields` entry of the map form may add `part_of: true`:
`{name: Parent, targets: [group], part_of: true}`. A record naming another through that field is part of it. A `part_of` field names one record: when it
resolves to more than one record of a listed type (other than the record itself), the record has no `parent`, the export lists
them in `parent_ambiguous` and none of them lists it as a child; a reference that resolves to a record whose header cannot be
read names no parent.
`urzua export --format json` reads `parent`, `children`, `children_by_state` and
`state_disagrees_with_children` from this declaration alone (`SPEC-1`), `urzua board` draws its tree from it, and
`roadmap.group_by` follows a record to its parents for a value the record does not carry. A configuration that
declares no `part_of` has no tree: its types are flat groups. Load errors: `part_of: true` without `targets` (a
containment field names the types it may point at), and `part_of: true` on more than one field of one type (a record
has one parent). `part_of: false` declares nothing. The engine reads no field or type by name for this.

`provisional` (`MILE-154`, from the `MILE-127` decision) splits `relation.pair-reciprocity` by the
**claimant's** status, read from its `Status` role field by exact comparison. A claim from a record
whose status is listed in `provisional.statuses` and that the peer does not echo is reported at
`provisional.level` (`warn` by default), with the message saying so; a claim from any other status
keeps the rule's own level, so it is an error once the claimant is accepted. A claim already echoed
by the peer's inverse field is settled and is not reported at either level. A claim echoed only in a
differently named, unpaired field (a pending field) is not an echo, so it is held to the provisional
level, unless the pair declares `provisional.acknowledged_by` (`MILE-163`): then a provisional claim
whose peer names the claimant in that field is settled by the peer's own declaration and is not
reported. The field is read only for a provisional claim; a claim from any other status still needs the
inverse relation. It must be a non-blank field in the `required_fields` or `known_fields` of a type the
pair carries, and not itself a pair field, or the load is refused. A status listed that no record type declares in
`statuses.values`, a blank or duplicated status, an empty list, or a `level` other than `warn` and
`error` is refused at load, so the split cannot silently apply to nothing.

The narrowest reading of what `RFC-47` leaves open, each a decision recorded here until an ADR
revisits it:

- **Per-type binding** (`MILE-155`). Optional. A pair's two names are global by default: every type
  that declares a name in `required_fields` or `known_fields` carries that side, and a claim to a
  type that does not declare the echoing field is an unechoed claim. A pair that declares
  `types: [rfc]` is carried by those record types only: a record of another type is not that pair's
  business (its fields are not slots), and a claim whose target is another type is not judged: it is
  counted in the population as eligible and unexamined (not out of scope), not reported as unechoed, because that type cannot hold the
  inverse field. Each listed type must be a configured record type declaring at least one of the
  pair's fields; an empty or duplicated list is refused at load. `relation_fields` is unchanged and
  still binds only the fixed roles.
- **Config shape.** Top-level `relation_pairs`, not per type.
- **Fixed `RelationRole` set.** Unchanged. `Supersession` keeps its combined
  `Supersedes / Superseded-by` key and `relation.supersession-reciprocity` stays beside the general
  rule: folding it in would change findings (it reads one combined key with no direction), so it is
  not replaced. This repository declares no pair for it. A type that declares `statuses.superseded` may name a
  side of a pair as its supersession field, and then links with the pair's two fields (`ADR-117`).
- **Combined keys.** Not supported by `relation_pairs`; a `combined` key is rejected as an unknown
  key. A pair names two distinct fields.
- **`Amends` one-way.** Not decided. A corpus that wants `Amends` / `Amended-by` echoed declares that
  pair; one that treats `Amends` as one-way declares none. This repository declares none, so `BUG-17`
  stays `Open`.
- **`advisory`.** Refused at load. The rule's declared level is the repository's severity
  (`MILE-80`), so a per-pair severity has nothing to set.
- **Direction-mismatch.** `relation.direction-mismatch` is not built; an unechoed claim already
  reports a mismatched direction, because the echo is read from the opposite field.

### Sequencing: `acyclic` (`MILE-27`, `RFC-48`)

`acyclic: true` declares the pair a sequencing relation that must not loop. The graph has one edge per
resolved claim, drawn the way the field declares it: `A.forward = B` is `A -> B` ("A cannot finish
until B does"), and `A.inverse = B` is `B -> A`, so a record that writes only the inverse side still
takes part. Two rules read acyclic pairs, and only those:

- `sequence.cycle` reports every record on a cycle, with a shortest cycle through it
  (`MILE-1 -> MILE-2 -> MILE-1`). A record that names itself is a cycle of one. The cycle may cross
  record types where the pair allows it. A record is reported even when it wrote none of the claims
  that close the loop.
- `sequence.unresolved-blocker` reports a value in either field that names no record: a reference
  that resolves to no discovered record, and a comma-separated entry that is not a record reference
  (prose), so prose cannot sit in the field and be dropped from the graph unseen. An entry is a
  reference only when the whole trimmed entry is one record reference: `MILE-4 MILE-5` and
  `MILE-5 (see note)` are prose. The nothing-here sentinel and an unwritten field are not findings.
  A target whose header cannot be read is disclosed under its own entry, not blamed on the citer.
  A claim a pointer rule already reports is not reported again (see Overlap below).

Readings of what `RFC-48` leaves open, decided in `ADR-76`:

- **`reciprocity` is independent of `acyclic`.** `none` is the intended spelling for a pair whose
  inverse is computed, never written (`Depends-on` / `Blocks`); `required` also works and adds the
  echo check.
- **`provisional` and `types` apply as for any pair.** A claim to a type outside `types` is no edge.
  `provisional` does not soften either sequence rule.
- **A written `Blocks` is an edge.** `RFC-48` calls `Blocks` derived and never written; it is declared
  only because a pair must name two fields some type declares. A repository follows `RFC-48` by writing
  `Depends-on` only. A `Blocks` that is written still counts, because reading the forward field alone
  would hide a loop through it.
- **Edges are only resolved claims.** A claim that resolves to nothing is `sequence.unresolved-blocker`'s,
  and does not hide a real cycle among the claims that resolve. An edge into a record whose header
  cannot be read is dropped too, so a cycle through such a record is not seen; the record is disclosed
  in the rule's population.
- **One graph per pair, except `roadmap.pairs`.** `sequence.cycle` reads each `acyclic` pair on its own, so a loop that crosses two acyclic pairs is not detected, unless both pairs are named in `roadmap.pairs`: those are read as one graph and the loop is reported (below).
- **One finding per record on a cycle.** A large cycle yields one finding per member, by design, so a
  diff-scoped run that examines one member still sees it.
- **Overlap.** When a pair field is also one of the type's `pointer_fields`, `sequence.unresolved-blocker`
  skips what the pointer rules already report: an unresolved target when `pointer.resolution` is
  enabled, and a prose entry when `header.pointer-field-clean` is enabled. In a repository that follows
  `RFC-48` (`Depends-on` a pointer field, both rules on) it therefore reports nothing and acts as a
  guard for the roadmap: the graph is only computed when no claim was dropped.
- **Which pairs are dependencies: `roadmap.pairs`** (`ADR-83`). A pair can be `acyclic` without being a
  dependency: a containment pair (`Parent`/`Children`) is checked for cycles, but a child does not wait
  on its parent finishing. The top-level `roadmap: {pairs: [name, ...]}` names the `relation_pairs`
  entries that are dependencies, and the derived `blocked` value reads exactly those, so `check` and
  the roadmap command cannot disagree. Each name must be a declared pair that sets `acyclic: true`,
  listed once; anything else is a load error. `sequence.unresolved-blocker` reads every `acyclic` pair.
  `sequence.cycle` reads the pairs named here as one graph (`MILE-192`, `ADR-82`), so a loop that uses an
  edge of each of two of them is reported; an `acyclic` pair not named here, and every pair when
  `roadmap.pairs` is absent, is read on its own.
- **The derived `blocked` value** is read from these edges by `sequence.status-agreement` (see
  `statuses.progress` and `statuses.blocked`).
- **Not built here.** `sequence.phase-order`, `sequence.failed-dependency`,
  `sequence.terminal-parent-open-child` and the `condition` record type are `RFC-48`'s other parts and
  belong to other milestones. `urzua roadmap` is built (`MILE-182`, `ADR-82`) and reads the same
  `roadmap.pairs` as the derived `blocked` value, below.

### `roadmap` (`ADR-82`, `MILE-182`)

```yaml
roadmap:
  pairs: ["sequencing"]          # relation_pairs entries that are dependencies
  group_by: ["Phase", "Track"]   # header fields to group by, outermost first
  work_types: ["milestone", "bug"]  # record types that are work; absent means every type
```

`urzua roadmap` (output in `SPEC-2`) computes one graph over the pairs `pairs` names. A pair can be
`acyclic` without being a dependency: a containment pair (`Parent`/`Children`) is checked for cycles,
but a child does not wait on its parent finishing, so only the pairs named here order work. Both keys
are optional and default to empty, and so is `work_types`. Absent `pairs` means no roadmap: the command says so in a note and
`export --format json` carries no `roadmap` key.

- `pairs`: each name must be a declared `relation_pairs` entry that sets `acyclic: true`, listed once.
  `sequence.cycle` reads these pairs as one graph, the graph `urzua roadmap` reads, so `check` and the
  roadmap agree on a loop that crosses pairs (`SPEC-2`).
- `group_by`: each name must be a field some record type declares (`required_fields` or
  `known_fields`), listed once, with no surrounding whitespace. The engine names no grouping field.
  A field no open record carries is not an error; the roadmap notes it. A record that does not carry
  the field takes the value of its nearest ancestor that does, through the type's `part_of` field when it
  declares one; its own value wins. The group value is therefore not `null` under a child merely because the
  field lives on the parent.
- `work_types` (`ADR-82` Amendment of 2026-11-05, `MILE-196`): the `record_types` keys whose records the
  roadmap orders. A record of any other type still blocks its dependents but is not in `waves`,
  `ready`, `critical_path`, `records` or `groups`, and the output gains a `waiting_on` list (`SPEC-2`).
  The engine names no type: a repository lists the types that are work, and leaves out any type that
  models a fact, a signal or an awaited decision (`SPEC-23`). Absent, every type is work and the output
  is unchanged. `sequence.cycle` and `sequence.status-agreement` never read it. With no `pairs` it is
  accepted and inert.

Load-time errors, reported as `roadmap: ...`: a `pairs` name that is not a declared pair, one that does
not declare `acyclic: true`, a repeated `pairs` or `group_by` entry, a blank or padded `group_by` name,
a `group_by` name no type declares, and a `work_types` entry that is not a `record_types` key, that
is listed twice, or that is blank or padded, or an empty `work_types` list (a declaration that nothing
is work orders nothing). A declaration that can never apply would read as a clean
roadmap, so it is refused (`ADR-7`).

Enabling `sequence.cycle` or `sequence.unresolved-blocker` while no pair declares `acyclic: true` is a load error, for the reason
the pair rules refuse to run with no pair: it would examine nothing.

Load-time errors: a blank or duplicated pair name, a blank or whitespace-padded field name, a field
declared by no type (the pair could never examine a record), a field used by two pairs or twice by one
pair, an unknown `reciprocity`, and enabling either pair rule while no pair is declared. A pair field
declared as a `pointer_fields` entry is also resolved by `pointer.resolution`, so an unresolved
reference reports twice; keep pair fields outside `pointer_fields`, as `Supersedes / Superseded-by` is.

### A record type declared from configuration alone: `condition` (`MILE-187`, `RFC-48`)

A record type needs no engine support when its shape is made of primitives this file already
documents. `condition`, the record for a fact nobody builds, is the first such type; its schema,
statuses and `Signal` section are specified by `SPEC-23`.

| Type | Spec | Directory and identity | Statuses | Required by status |
|---|---|---|---|---|
| `condition` | `SPEC-23` | `docs/conditions`, prefix `COND`, `COND-NNNN-slug.md` | `Open` (initial) moves to `Met` (success) or `Dropped` (failure), both terminal | `Met-by` in `Met` |

The declaration uses `dir`, `prefix`, `identity`, `statuses` (`values`, `success`, `failure`,
`initial`, `transitions`, `require`), `sections` and `spec`, and nothing else. No rule, option or
code path reads the name `condition`: the same declaration under another type name, prefix and
directory reports the same findings and the same roadmap (a fixture proves it). A `Depends-on` from
any record that declares the field resolves to a condition through the sequencing pair like any other
record, which needs `cross_type: true` on that pair as here. A type's effective prefix defaults to its
upper-cased name (`CONDITION`), so a type whose prefix differs from its name declares `prefix`.

## `urzua doctor`

**Specified in full by SPEC-15.** Reports on the tool's own configuration and invocation health —
a real, standalone feature area with its own output shape and bug history, not a detail of how
config is structured.

## Success criteria

1. Both target codebases run green under one binary with no code change and no escape hatch.
2. Their two configs are diffable against each other, and the diff is a readable statement of how
   the corpora genuinely differ.
3. Every rule in SPEC-2 is reachable from config, and `doctor` (SPEC-15) lists the ones that are
   off. The first half holds: `MILE-80` shipped the `rules` table, every rule is opt-in, and each
   carries a declared level. The second does not — `doctor` emits no rule information at all, so a
   corpus cannot learn from it which checks are not running (`BUG-40`).
4. If (1) fails, the failure is recorded as a schema finding with the specific rule that could not
   be expressed — not patched around with a code path for one repo.

Criterion 4 is the point of the spec. The claim is only worth something if we would notice it being
false.

## Supported schema versions

`schema_version` is the first key of every config and is required (`ADR-12`, `ADR-52`). A release
reads the current version `N` and the one before it, `N-1` (`ADR-77`, decided in `RFC-49`); a version
older than `N-1` or newer than `N` is outside the window. Each release is one row; its upgrade step is
the one from the row's older version to its newer.

| Release | Reads | Writes |
|---|---|---|
| `0.4.0` | 1, 2 | 2 |

`urzua check` and every other command that loads the config behave in one of three ways:

- **At `N`.** Read as written.
- **At `N-1`.** Upgraded in memory to `N` before any rule runs, so a rule only ever sees the current
  shape. `config.schema-version-outdated` (`SPEC-2`) reports one warning on the config file, naming the
  version found, the current version, the keys the upgrade dropped and the command that rewrites the
  file. Under `fail_on: warning` that fails a strict repository until the file is migrated. The rule is
  opt-in like every rule, and the upgrade enables it (the upgraded config and the file `migrate config`
  writes both name it at `warn`), so a config upgraded once is reported by the next release that moves
  the version again.
- **Outside the window.** The run does not start: exit 2, `status: not-run`, the usual `error`
  sentence, and a `schema_version_error` object:

  ```json
  {
    "found": 7,
    "supported": [1, 2],
    "current": 2,
    "migration": { "release": null, "command": null, "note": "this config is newer than this build; ..." }
  }
  ```

  `migration.release` is the oldest release that still reads `found` and `migration.command` the
  command to run with it (`urzua migrate config`); both are `null` when no release reads `found` (a
  version newer than `current`, or one no release ever read), and `note` says what to do either way.
  Nothing else in the file is read first, so a bad key in a config of the wrong version is not reported
  in place of the version.

`urzua migrate config` (`SPEC-14`) rewrites an `N-1` config to `N` in place, keeping its comments, and
lists every key it added, changed, renamed, moved or dropped. A second run reports `nothing-to-do`.
It never reads a version outside the window, so there is no chain of steps: an adopter who skips a
release installs the older release that reads their version, migrates, and moves on.

### Version 1

Version 1 is the shape `.urzua/config.yaml` had from its introduction (`ADR-52`) until `MILE-80` made
every rule opt-in. It was current on `main` for a day and no release read it as YAML: the `0.3.0`
release read `.urzua/config.toml` at `schema_version: 1`, a format nothing reads any more (`ADR-54`). The
upgrade to version 2 does exactly what that break did:

- **No `rules` table.** A version-1 build ran every rule, each at a severity the rule chose, and a
  version-1 config with a `rules` key is refused as not a version-1 config. The upgrade names every
  rule the version-1 build ran, at the severity it ran, so the config keeps running what it ran:
  `header.required-fields`, `config.pointer-declaration-missing`, `config.pointer-field-not-known`,
  `config.pointer-narrative-overlap`, `pointer.resolution`, `filename.title-consistency`,
  `revision-log.change-class-required` and `relation.supersession-reciprocity` at `error`;
  `header.field-set-consistency`, `type.no-declared-spec`, `header.pointer-field-clean`,
  `embodiment.consistency` and `embodiment.locator-promotion-candidate` at `warn`; and `field.quality`
  at `error` with `field.pending` at `warn`, the two halves of one version-1 rule.
- **Dropped, and reported as dropped.** The per-type `header_layout` key and the rule that read it
  (`header.layout-consistency`); `header.deprecated-shape`, whose header shapes no release reads;
  `narrative-field.stale`, which version 2 refuses without a `terminal_statuses` list a version-1
  config had no place to declare; and `pointer.target-status`, which version 1 ran by announcing the
  status of every resolved reference and which version 2 runs only for statuses a repository declares.
- **Not converted.** A version-1 config that names a removed `header_shape` (`blockquote`,
  `bold-list`) is not made valid by the upgrade: those shapes are no longer read (`MILE-85`), so the
  upgraded config fails to load with that error and `migrate config` leaves the file as it was.
- **Refused.** A version-1 record type that omits `header_shape` meant `blockquote`, and the default
  is now `yaml-frontmatter`. The upgrade does not carry that across silently, and it cannot write
  `blockquote`, which no release reads (`ADR-54`: a break is a break). It refuses, in memory and in
  `migrate config`, with an error naming each such type (`record_types.<name>`), the removed shape and
  the repair: rewrite the type's records as YAML frontmatter and declare `header_shape:
  yaml-frontmatter` (or `none`) on the type. The file is left as it was.

### When a version bump is required

`schema_version` changes only for a break: a removed or renamed key, a changed meaning for an existing
key, or a default that changes behaviour for an unchanged config. An additive optional key whose
default preserves behaviour is not a break and needs no bump. A reviewer applies this to a config
change; a change that is a break and does not bump the version is a defect in the change.

A bump to `N+1` is one change that: raises `CURRENT_SCHEMA_VERSION`; replaces the upgrade step in
`urzua-core::schema_version` with the one from `N` to `N+1` (the previous step is deleted, not kept);
adds a row to the table above and to `RELEASES`; enables `config.schema-version-outdated` in the new
step; and adds a fixture config at each supported version to the acceptance corpora, with a case
proving each loads to the same effective config.

## Open questions

- **Can scoped overrides express per-package variation without becoming a second config format?**
  The moment overrides gain their own resolution order, this is per-package configs with extra
  steps.
- **Does the config need a version field?** Answered: it has one, `schema_version`, and a window of
  versions a release reads (see "Supported schema versions").
- **Where do back-pointer patterns live** — config, or fixed by the record format (ADR-2)? Making
  them configurable is what lets a corpus keep its existing `Implements:` convention; fixing them is
  what makes cross-repo resolution possible (roadmap Phase 4).

## References

- SPEC-2 — the rules this configures.
- RFC-11 §1 and §6 — boundaries and scope.
- ADR-4 — the layout this config sits at the root of.

## Rules

A repository declares which rules run and at what level. A rule that is not named does not run
(`ADR-53`), and appears in `rules_executed` as `not-enabled` rather than being omitted (`ADR-7`) --
"off" and "ran clean" must stay distinguishable.

One rule runs without being named: `identity.record-symlink-escapes` is on for every configuration at `error`
(`SPEC-2`, "Rules that are on by default"). A declared level stands, `off` included: `warn` reports a record that is a
link without blocking, and `off` reads it through the link and reports no finding (every `check` then carries a
warning notice naming the rule), which accepts the route `SPEC-2` and
`ADR-89` (amendment of 2026-11-14) describe. `urzua init` writes no entry for it.
`embodiment.pin-stale` is on for every configuration at `warn` too (maintainer decision, 2026-11-14: on by
default); a repository declares another level, or `off`, under `rules:`, and `urzua init` writes no entry for it.

```yaml
rules:
  header.required-fields: error
  embodiment.consistency: warn
  pointer.target-status:
    level: warn
    not_in: ["Superseded"]
```

A level is `off`, `info`, `warn` or `error`, written bare or as a table when the rule takes options. The
declared level **replaces** whatever severity the rule body chose: one rule, one level.

**`info`** (`ADR-87`) is an opt-in reporting level for an advisory rule: the rule runs, and its findings
carry `severity: "info"`, with rule, file, line, population and `suggested_action` exactly as at
`warn`. They are listed and counted in `findings` and `status`, and they never set `blocking` and never
fail `fail_on`, under either value. A waiver covers one like any other finding. A rule set to `info`
reports nothing above `info`: a `field_levels` entry or a boundary `severity` declared `warn` or
`error` does not lift it. Any other level string is refused at load, and the message lists the four
(`"off"`, `"info"`, `"warn"`, `"error"`); no value is ever read as `error` by default.

Two things are load-time errors rather than silent no-ops, because a check that never runs is
indistinguishable in the report from one that ran clean:

- a rule name this build does not ship -- the error names the valid set
- an option on a rule that does not take it

### Severity per field (`MILE-140`)

`field.quality`, `field.pending` and `status.required-field-missing` report one finding per field.
Each takes an optional `field_levels` map from a field name to `info`, `warn` or `error`. Without it, the
rule's `level` is every finding's severity, as before.

```yaml
rules:
  status.required-field-missing:
    level: warn                                      # the level for every field not listed
    field_levels: {Deciders: error, Reviewers: warn} # a missing Deciders blocks; Reviewers only warns
```

- A finding for a listed field has that field's level; a finding for any other field has the rule's
  `level`. The rule's `level` still decides whether the rule runs: `off` runs nothing, whatever
  `field_levels` says.
- A field name matches exactly. It must be a `required_fields` or `known_fields` entry of some
  record type.
- A level is `info`, `warn` or `error`. `off` is refused (a field is switched off by not declaring it), as
  are an empty map, a field no type declares, and the option on any rule not named above.

### Evidence pins, a grace window and a claim age (`MILE-129`)

`embodiment.consistency` takes two optional day-count options and reads one optional locator
suffix. Each is off until written, and a repository that writes none sees no change.

```yaml
rules:
  embodiment.consistency:
    level: warn
    drift_grace_days: 7      # a locator changed fewer than 7 days ago is not yet drift
    claim_max_age_days: 180  # warn when the Realized-by line was last touched over 180 days ago
```

- `drift_grace_days` (whole days, `0` or more): drift is not reported while the cited file's last
  commit is newer than the window, so a code change can land before its record catches up. Once the
  window passes the drift reports.
- `drift_audit_field` (a field name some record type declares; needs `drift_grace_days`): a record
  that carries a `YYYY-MM-DD` date in that field is held back while that date is newer than the
  window, in place of the cited file's last commit, so the window counts from the day the evidence
  was last audited. A record without the field, or with a blank one, counts from the file's last
  commit as before; a malformed date, or one after today (UTC), is a warning from
  `embodiment.consistency` naming the value and falls back the same way (a date written forward would hold
  drift back for ever). A blank name, an undeclared field, or the option without
  `drift_grace_days` is a load error.
- `claim_max_age_days` (whole days): a warning when the commit that last touched the record's
  `Realized-by` line is older than the limit, whether or not the evidence changed. Age is counted in
  whole 24-hour days from the commit's timestamp to the current time, the same in every time zone;
  every date this engine compares, a suppression's `Expires` included, is a UTC date. It reports in
  addition to any disagreement, and a record whose line git cannot date is not warned.
- A locator written `code:path/to/file.rs@sha256:<64 lowercase hex>` is pinned to that content hash
  (`sha256sum path/to/file.rs`). A pinned locator drifts exactly when the file's current hash
  differs, and git history is not consulted for it, so an unrelated commit never reports and a
  change made after the record was written does. Any other suffix is not a pin and stays part of the
  path. Re-pinning is `urzua fix --rebaseline` (`SPEC-8`), or a hand edit of the hash on the `Realized-by` line.
  A locator may also carry a scope and be pinned to one item (below).

Both options belong to `embodiment.consistency` alone; on any other rule they are the usual
option-on-a-rule-that-does-not-take-it load error.

### Drift baseline: `drift_baseline` (`MILE-49`)

A corpus adopting urzua on existing code can show drift nobody caused today. `drift_baseline` names a git ref,
and drift that predates it stops gating while drift introduced since it still does. It is opt-in and belongs to
`embodiment.consistency`; a configuration that does not declare it behaves as before.

```yaml
rules:
  embodiment.consistency:
    level: warn
    drift_baseline: {ref: v0.3.0}   # a tag or a commit sha
```

- `ref` (required, one key): a git tag or a commit sha. A blank ref, one that starts with `-`, one that holds
  whitespace, an unknown key beside it, or the value written as a bare string is a load error. Whether the ref
  resolves is judged when `check` runs, because a configuration cannot see the repository: a ref that names no
  commit stops the run (exit 2) and names the option and the ref. So does a ref that names a place that moves: a
  branch, a remote-tracking branch, `HEAD` or an expression built on it (`HEAD~3`), or any spelling that is
  neither a tag nor a commit sha. A baseline that followed a branch would hold out every drift already merged
  into it, so `introduced` would read `0` while the notice said drift since the baseline is reported (the
  first-run review, finding 1.4; `ADR-91` amendment of 2026-11-14). It is never read as "no pre-existing drift", which would put the whole
  backlog back on the gate. A shallow clone that lacks the commit fails the same way.
- Drift is judged as it stood at the ref. A record is pre-existing when it existed at the ref, every locator that
  drifts now is the same locator (same category, spelling and pin) that its copy at the ref cited and had
  drifted, and the commit that last changed each cited file (for a directory or glob, the newest of its files) is
  the baseline commit or an ancestor of it. A record added after the ref, a pin edited or renewed after it, a file
  changed after it (even where an earlier change had already drifted it), and a commit git cannot place all count
  as introduced.
- A pre-existing record agrees with its computed tier or with a stated drift state, so it draws no finding and does
  not gate under any `fail_on`. It is listed in the `embodiment-drift-baselined` info notice and counted in the
  report's `baseline` object (`SPEC-2`).
- The option holds no list of records or findings, so there is nothing to keep in step with the corpus: the
  baseline retires itself as records are re-verified, advancing the ref moves it, and deleting the option removes it.
  A whole-corpus run in which it holds nothing out says so in `embodiment-drift-baseline-unused`.
- `urzua fix` and `urzua reverify` read no baseline; `--base` composes with it.

### Claim expiry: `embodiment.claim-expired` (`ADR-97`, `MILE-129`)

`embodiment.claim-expired` expires a claim after a period declared per record type, status and
evidence tier, at the level the repository declares. It is opt-in: a configuration that does not
declare it runs no new rule, reports nothing new and loads and reports as before, byte for byte.
`claim_max_age_days` (above) is unchanged and stays supported; declaring both is a load error that
names both, since they would report the same claim twice.

```yaml
rules:
  embodiment.claim-expired:
    level: warn               # info | warn | error; the ceiling for every entry below
    anchor_field: Last-audited
    require_pin: [code, test] # evidence categories whose locators must be pinned to be renewed
    drift: {code: block, test: block, spec: acknowledge} # what drift does to a renewal, per category
    max_batch: 10             # most records one `reverify --apply` may name
    periods:
      - {type: milestone, status: [Done],              days: 45, spread_days: 45}
      - {type: bug,       status: [Fixed],             days: 60, spread_days: 60}
      - {type: spec,      status: [Shipped, Accepted], days: 60, spread_days: 60}
      - {type: adr,       status: [Accepted],          days: 90, spread_days: 90}
      # a narrower entry wins: spec-tier evidence only, a longer period, advisory
      - {type: adr, status: [Accepted], tier: Specified, days: 180, level: info}
```

- **`periods`** is a list of maps (`ADR-64`, no string mini-language) and is required. An entry has
  `type` (a declared record type that declares its evidence locator field), optional `status` (a list
  of that type's `statuses.values`), optional `tier` (a state of the `embodiment` declaration, the
  *computed* one: what the record's locators compute to, not the stated `Embodiment`, so a milestone
  or bug that states none is judged), `days` (whole days, 1 or more), optional `spread_days` (whole
  days, 0 or more, default 0) and optional `level`.
- **The most specific entry wins.** `type`, `status` and `tier` outrank `type` and `status`, which
  outrank `type` alone. Two entries of equal specificity that can match one record are a load error.
  A record of a listed type that no entry matches is eligible and not examined.
- **`level` per entry** is `info`, `warn` or `error`, defaults to the rule's and is held to it: the
  rule's level is a ceiling, an entry cannot raise a finding above it (`ADR-87`). `off` is refused.
- **`anchor_field`** names a field every listed type declares (`required_fields` or `known_fields`).
  It is optional; without it a claim is dated by its `Realized-by` line only and `urzua reverify`
  cannot renew it.
- **`require_pin`** lists evidence categories as the `embodiment` declaration names them (`code`,
  `test`, `spec` by default); an unknown one is a load error. It defaults to empty. `max_batch` is a
  whole number, 1 or more, defaulting to 1. Both are read by `urzua reverify` (`SPEC-8`).
- **`drift`** (`ADR-97`, amendment of 2026-11-09) is a map from an evidence category, as the
  `embodiment` declaration names it (`code`, `test`, `spec` by default), to what drift of a locator of
  that category since the claim's `Realized-by` line was last touched does to a renewal by `urzua
  reverify`: `block` refuses the renewal until the locator is re-pinned (a pinned locator by `fix
  --rebaseline`, an unpinned one in a `require_pin` category by `reverify --pin-only`); `acknowledge`
  lets `reverify --apply` renew, and the `Re-verified` row names each drifted locator of the category
  (a cited record by its id and its newest revision-log date, any other file by its path, the
  prefix of the hash read and the commit that last changed it) together with the reviewer's
  `--reason`, and re-pins a drifted pinned locator of the category in the same act, recording old ->
  new hash; `ignore` leaves the category's
  drift out of renewal, unlisted. A category not named is `block`, so a configuration without `drift`
  behaves as before. An unknown category (the load error lists the declared ones), a category written twice (keys that differ only by whitespace are one), an unknown policy
  (it lists `block`, `acknowledge`, `ignore`) and the option on any other rule are load errors. It
  changes only what `reverify` refuses and writes: `embodiment.consistency` reports the same drift
  either way.
- **Nothing is dropped silently.** An unknown type, status or tier, `days` of 0, an unknown key, an
  `anchor_field` a listed type does not declare, a type with no locator field, an empty `periods`
  and every option on any other rule are load errors. A `periods` entry whose type holds claims
  (a record with a locator) and covers none of them is reported by `config.scope-matches-nothing`; an
  entry for a type with no claim yet is not, as an empty corpus reports nothing for any rule.
- **Which records are judged.** A record of a listed type that has the type's evidence locator field
  and whose status matches an entry. A record whose status is in the type's `claim_retained`, or that
  states a `sticky_states` value of `embodiment.consistency`, is not. Unlike that rule the record
  need not state `Embodiment`: a `Done` milestone's claim is its `Status`.
- **Age and the anchor.** Age is whole UTC days from the claim's anchor to today. The anchor is the
  date in `anchor_field` (`YYYY-MM-DD`, written only by `urzua reverify`), otherwise the date of the
  commit that last touched the record's `Realized-by` line (`claim_max_age_days`' measure; a line
  not yet committed is touched today). A malformed date, or one in the future, is reported
  (`claim-anchor-invalid`) and falls back to the line. A claim expires when its age exceeds `days`
  plus its offset.
- **`spread_days`, the first expiry.** A record with no valid `anchor_field` date has its period
  lengthened by a deterministic offset of 0 to `spread_days` days: the first 8 bytes of the SHA-256 of
  its `Stable-Id` text as a big-endian number, modulo `spread_days + 1`. Nothing is written to the
  record and no run date is stored, so every run and every machine agrees. The offset ends when the
  record carries a valid date (after its first `reverify`), delays and never hastens, and is named in
  the finding; a record with no `Stable-Id` gets 0 and the message says so. Absent `spread_days` gives
  no offset.
- **Drift and expiry are independent.** Both report on one record, `drift_grace_days` does not delay
  expiry, and neither suppresses the other. A waiver suppresses the finding and does not renew the
  claim; a waiver with no `Expires` is governed by the `permanent` declaration (`ADR-86`), which
  closes permanence for a rule it does not list.
- **`embodiment.claim-renewal-unattested`** is a second opt-in rule, declared beside it and needing
  its `anchor_field`. On `check --base` it reports a changed record whose anchor date is newer than
  its merge-base copy's and which gained no `Re-verified` revision row dated that day, or whose
  anchor the merge-base copy carried and the branch removed. A `Re-verified` row counts only in the
  exact shape `reverify` writes. It also reports a drift-acknowledging row the branch added that
  names a locator which had not drifted at the merge base, or whose `Evidence:` list is not the
  record's current locators. It is not-applicable without `--base`, and cannot see a record that
  never carried the field or one new in the diff.

### Scoped evidence pins and locator resolvers (`ADR-74`, `MILE-185`)

A `Realized-by` locator may carry a scope between its path and its pin, so a pin hashes one item
and not the whole file. A repository that writes no scope and declares no resolver sees no change,
and a file-level pin keeps the meaning above.

**Grammar and parse order.** After the `spec:`, `code:` or `test:` prefix:

```text
locator := path [ "#" scope ] [ "@" anchor ]
scope   := range | symbol
range   := "L" N [ "-L" M ]      N and M decimal, no leading zero, 1 <= N <= M
symbol  := seg ( "::" ( seg | "<" seg ">" ) )* [ "[" kind "]" ]
                                         seg := [A-Za-z_] [A-Za-z0-9_.-]*
kind    := [A-Za-z_] [A-Za-z0-9_-]*      only after a member: at least one `::`, last segment a seg
anchor  := "sha256:" 64 lowercase hex  |  7 to 64 lowercase hex (a commit)
```

The parser takes, in order: (1) a trailing `@sha256:` and exactly 64 lowercase hex; (2) otherwise a
trailing `@` and 7 to 64 lowercase hex, the reserved commit anchor; (3) in what remains, the text
after the last `#` as the scope only if it matches `scope`, else the whole text is the path. A
scope that begins `L` and a digit is never a symbol: it is a range or malformed (`L10` is a range;
`L10x`, `L0`, `L010`, `L10-40` and `L40-L10` are malformed). `<Trait>` is never the first segment. A
locator with both anchors, a `@sha256:` that is not a pin, or a glob with a scope is malformed. A
path that contains `#` and fails the grammar is reported as malformed, never as a path missing from
the tree; there is no escape, so a file whose name ends `#word` cannot be cited. A commit anchor
parses and is reported `commit anchor not yet supported` (it is reserved for `MILE-84`).

A `[kind]` suffix (`ADR-74`, amendment of 2026-11-22) selects the member entries of that declared
kind: `Type::name[fn]`, `Type::<Trait>::name[field]`. It sits at the end of the symbol, before any
anchor. `[` and `]` are not in `seg`, so no scope that parsed before has a different meaning. A tail
whose text before its first `[` is a symbol, and whose suffix is not one well-formed `[kind]` after a
member (`A::b[]`, `A::b[f.n]`, `A::b[fn]x`, `A[fn]`, `A::<T>[fn]`), is a malformed kind, never a
path; a tail that is no symbol before its `[` is still part of the path.

**The hashed bytes.** A scope resolves to a contiguous span of whole lines. The pinned bytes are
those lines, each with at most one trailing `\r` removed, joined by `\n`, with no trailing newline,
read as UTF-8 with a leading U+FEFF dropped. Lines are split on `\n`; a final newline does not
start a line. A file that is not valid UTF-8 cannot carry a scoped pin. Nothing else is normalised:
a whitespace or comment edit inside the item is drift. The pin is the lowercase hex SHA-256 of those
bytes: `urzua explain <path>#<scope>` prints it, and for a span it reproduces with
`sed -n '<start>,<end>p' <path> | tr -d '\r' | sed -z 's/\n$//' | sha256sum` on a file without a BOM
or a bare `\r`. A file-level pin is unchanged and still hashes the raw bytes of the file.

**Resolvers.** `locator_resolvers` is a top-level list. The engine ships no language knowledge; a
symbol scope needs a resolver covering the file, and a line range needs none.

```yaml
locator_resolvers:
  - name: rust                  # required, unique
    glob: "**/*.rs"             # the files it covers; one resolver per file
    start: '^\s*(pub\s+)?(fn|struct)\s+{symbol}\b'   # first line of a plain symbol
    end: brace_balanced
    leading: '^\s*(#\[|///)'    # optional: contiguous lines above that are part of the item
    container:                  # optional: `Type::member` is found inside these spans
      start: '^\s*(impl(<.*?>)?\s+|(pub\s+)?struct\s+){symbol}(<[^{]*>)?\s*(where\b.*|\{.*)?$'
      end: brace_balanced       # brace_balanced, indent or heading
      spans: all                # `all`: every match is a candidate span; default `one`: exactly one
    member:                     # the item inside a container span, with its own start and end kind;
                                # one mapping, or a list when members end differently
      - start: '^\s*(pub\s+)?fn\s+{symbol}\b'
        end: brace_balanced
        kind: fn                # optional: `Type::name[fn]` selects this entry
      - start: '^\s*(pub\s+)?{symbol}\s*:([^:]|$)'   # a struct field, up to the next field
        end: indent
        kind: field
    trait_container:            # `Type::<Trait>` and `Type::<Trait>::member`
      start: '^\s*impl(<.*?>)?\s+([A-Za-z_][A-Za-z0-9_]*::)*{trait}(<[^{]*>)?\s+for\s+{symbol}\b'
      end: brace_balanced
      spans: all
```

Patterns are regular expressions matched against one line. `{symbol}` (and `{trait}`) are replaced by
the regular-expression-escaped text from the record, so a `.` in a symbol is a literal dot. A
`start`, `container.start` and every `member.start` must contain `{symbol}`, a `trait_container.start`
also `{trait}`; a malformed pattern or glob, a missing placeholder, a `member` (any entry of a list) with no `container`
or `trait_container` or the reverse for `container`, a `container` end kind other than
`brace_balanced`, `indent` or `heading`, an unknown key, a repeated name, two resolvers with the
same glob, a member `kind` that does not match `[A-Za-z_][A-Za-z0-9_-]*` and two member entries of
one resolver with the same `kind` are config-load errors, each naming the resolver. The engine knows
no kind names: a kind is whatever the resolver declares. A file covered by two different globs is reported where a scope
in it is resolved, never resolved by the first.

**End kinds (normative, append-only).** An end kind finds the last line of an item from its first
line. A shipped kind never changes; a fix ships under a new name.

| Kind | The last line is | Blind to |
|---|---|---|
| `brace_balanced` | the first line at which the count of `{` minus `}`, counted over every character from the first line, returns to zero after a `{` has been seen | braces in strings and comments |
| `indent` | the last non-blank line before the next non-blank line indented no deeper than the first (leading whitespace characters counted; the end of file also ends it) | tabs, odd blank lines |
| `heading` | the last non-blank line before the next Markdown heading of the same or a higher level; the first line must be a heading (`#` to `######` and a space) | `#` lines in fenced code |
| `blank_line` | the line before the next blank (whitespace-only) line, or the last line | |
| `semicolon` | the first line, counting braces from the item's first line, at which the brace count is zero and the line ends in `;` (after trailing whitespace) | |

A resolver has one end kind for its plain `start`, so it should list only keywords whose items end
the same way. An item that ends at a `;` rather than a brace (`const`, `static`, `type`, `mod x;`
in Rust) is kept out of a `brace_balanced` start: under it the span would run on into the next
item, so it is left unaddressable by symbol (a not-found failure) and is pinned by line range, or
as a `semicolon`-ended `member` of its container (vector 18).

**Resolution.** A plain `Name` is the lines whose text matches `start`, anywhere in the file:
none is not found, more than one is ambiguous and reported with the line of each candidate, exactly
one is the item (extended upward over `leading`). `Type::member` finds the container spans of
`Type` (none: container not found; several without `spans: all`: ambiguous), then the lines
matching a `member.start` (every entry of a `member` list is tried) that are direct children of any
of those spans, counted together across spans and across entries: none is not found, more than one
is ambiguous (a line two entries both match counts twice, so is ambiguous), one is the item, ended
by the end kind of the entry that matched it. A `member` list is how one resolver addresses items
that end differently, such as a Rust method (`brace_balanced`) and a struct field (`indent`, up to
the next field or the closing brace: the closing `>,` of a field whose type spans lines is level
with the field and is not part of the span). The container may match a `struct` as well as an
`impl`, so `Type::field` is found in the struct's span and `Type::method` in the impls'; a name used
by both is ambiguous unless the locator selects one by kind. With a `[kind]` suffix only the member
entries declaring that kind are tried, counted by the same rule: none matching is not found (naming
the kind), more than one is still ambiguous, and a kind no entry of the resolver declares is
reported as such, with the kinds it does declare, never ignored. Without a suffix every entry is
tried, kinds declared or not, exactly as before. A direct child of a `brace_balanced`
container is a line that starts at brace depth one; of an `indent` container, a line at the
indentation of the container's first non-blank body line; of a `heading` container, a heading one
level deeper. A match deeper inside another member (a nested `fn`) is not a candidate. A member's
end is searched only within its container span. `Type::<Trait>::member` is the same over the
`trait_container` spans; `Type::<Trait>` alone is the whole impl, which must be unique. A member of
a member (`A::b::c`) and a form the resolver declares nothing for are reported unsupported. Types
of the same name in different inline modules are one namespace in the first build.

**Reasons.** `embodiment.locator-exists` reports, once per locator, with the locator and the cause:
the path is missing or untracked; the locator does not parse (naming the grammar); the file is not
valid UTF-8; no resolver covers the file, or several do; the symbol, container or member is not
found; the kind is declared by no member entry; it is ambiguous (with the candidate lines); the form is unsupported for that resolver; the
end is not found; the range lies beyond the end of the file; a commit anchor is not yet supported;
and a scope given without a pin (drift is then judged on the whole file). A locator reported this
way is not also judged for drift.

**Drift.** A scoped pin drifts when the hash of its resolved span differs from the pin. The cited
file's last commit says nothing about the scope, so there is no file-based grace window for it: a
mismatch is drift at once, unless the record declares an audit date (`drift_audit_field`), in which
case the window counts from that date as for a file-level pin. A scope without a pin has no effect
on drift, which is judged on the whole file, and is reported as above. When such a scope also does
not resolve, the two points of `ADR-74` hold together: `embodiment.locator-exists` reports the
unresolved scope (point 6) and drift is still judged on the whole file (point 8), because with no
pin there is no span hash to compare. A commit anchor is reported as unsupported and is not
judged for drift. `embodiment.locator-promotion-candidate`
and `urzua explain` key on the path. `urzua fix --rebaseline` re-pins a scoped pin and refuses one
that does not resolve (`SPEC-8`), and `urzua explain <path>#<scope>` prints the span and the pin to
write (`SPEC-13`).

**Test vectors (normative).** Each row is a resolver, a text and a scope, with the span (1-based,
inclusive) or the failure. Rows 1 to 12 use the `rust` resolver above with the `leading` pattern;
`T` is the text shown, lines numbered from 1.

| # | Text `T` (lines) | Scope | Result |
|---|---|---|---|
| 1 | `/// d` / `#[derive(X)]` / `struct A {` / `  a: u8,` / `}` | `A` | 1-5 (leading doc and attribute included) |
| 2 | `fn f() {` / `}` / `fn f() {` / `}` | `f` | ambiguous: lines 1, 3 |
| 3 | `fn f() {}` | `g` | not found |
| 4 | `fn o() {` / `  if x {` / `}` | `o` | the end is not found |
| 5 | `fn s() {` / `  let a = "}";` / `}` / `  more();` / `}` | `s` | 1-2 (the early end is not detected) |
| 6 | `impl A {` / `  fn f(&self) {}` / `}` / `impl<T> A {` / `  fn g(&self) {}` / `}` | `A::g` | 5-5 (found in the second block) |
| 7 | `impl A {` / `  fn f(&self) {}` / `}` / `impl A {` / `  fn f(&self) {}` / `}` | `A::f` | ambiguous: lines 2, 5 |
| 8 | `impl A {` / `  fn f(&self) {` / `    fn n() {}` / `  }` / `}` | `A::n` | not found (not a direct child) |
| 9 | `impl fmt::Display for A {` / `  fn fmt(&self) {}` / `}` | `A::<Display>::fmt` | 2-2 |
| 10 | `impl fmt::Display for A {` / `  fn fmt(&self) {}` / `}` | `A::<Display>` | 1-3 |
| 11 | `impl From<u8> for A {` / `  fn from(a: u8) {}` / `}` / `impl From<u16> for A {` / `  fn from(a: u16) {}` / `}` | `A::<From>::from` | ambiguous: lines 2, 5 |
| 12 | `impl A {` / `  fn f(&self) {}` / `}` | `A::f::g` | unsupported (member of a member) |
| 13 | `a` / `b` / `c` | `L2-L3` (no resolver) | 2-3 |
| 14 | `a` / `b` / `c` | `L2-L4` (no resolver) | the range lies beyond the end (3 lines) |
| 15 | `a:` / `  x: 1` / `` / `  y:` / `    z: 2` / `` / `b:` (`indent`, start `^\s*{symbol}:`) | `a` | 1-5 (trailing blank excluded) |
| 16 | `# T` / `## One` / `text` / `### Sub` / `more` / `## Two` (`heading`, start `^#+\s+{symbol}$`) | `One` | 2-5 |
| 17 | `k1:` / `  v` / `` / `k2:` (`blank_line`) | `k1` | 1-2 |
| 18 | `impl A {` / `  const X: Foo = Foo {` / `    a: 1;` / `  };` / `  const Y: u8 = 3;` / `}` (member `end: semicolon`, start `^\s*const\s+{symbol}\b`) | `A::X` | 2-4 |
| 21 | `struct A {` / `    /// d` / `    a: u8,` / `    b: u8,` / `}` (the `rust` resolver, its container also matching `struct`, and a second `member` entry `^\s*{symbol}\s*:([^:]|$)` with `end: indent`) | `A::a` | 2-3 (doc line included, `b` excluded) |
| 22 | as 21, with `impl A {` / `    fn a(&self) {}` / `}` appended | `A::a` | ambiguous: lines 3, 7 (a field and a method) |
| 23 | as 21 | `A::z` | not found |
| 24 | `struct A {` / `    b: Vec<` / `        u8,` / `    >,` / `    c: u8,` / `}` (resolver of 21) | `A::b` | 2-3 (the closing `>,` is level with the field and is not included) |
| 25 | as 22, the resolver of 21 with `kind: fn` on the `fn` entry and `kind: field` on the field entry | `A::a[field]` | 2-3 |
| 26 | as 25 | `A::a[fn]` | 7-7 |
| 27 | as 25 | `A::a` | ambiguous: lines 3, 7 (no suffix: as 22) |
| 28 | as 25 | `A::a[method]` | kind `method` is declared by no member entry (declared: fn, field) |
| 29 | as 25 | `A::b[fn]` | not found (member `b` of kind `fn`) |
| 19 | the bytes `a\r\nb\r\r\nc\n`, lines 1-3 | | pinned bytes `a\nb\r\nc` |
| 20 | the bytes `\uFEFFfn a() {\n}\n`, lines 1-2 | | pinned bytes `fn a() {\n}` |

### Locator kinds: files, directories and globs (`BUG-176`)

Which kinds of path a `Realized-by` locator may name, and which of those may carry a `@sha256:`
pin, are options of `embodiment.locator-exists`. Maintainer decision, 2026-11-05: this is
repository configuration, not engine policy.

```yaml
rules:
  embodiment.locator-exists:
    level: error
    locator_kinds: [file, directory, glob]   # default [file]
    pinnable: [file, directory]              # default [file]; each kind must also be in locator_kinds
```

- `locator_kinds` (optional, non-empty when given): `file`, `directory` and `glob`. A **file** is a
  git-tracked path present on disk, as always. A **glob** is a path holding `*`, `?` or `[`, matched
  with the diff rules' matcher (`Diff rule path options`: `*` within one component, `**` across
  components, `?` one character, `[abc]` a class); it covers the tracked files it matches, and a
  glob that names a directory covers the files below it. A **directory** is any other path with a
  tracked file below it, compared by path component. A path that is itself a tracked file is a file
  whatever characters its name holds. The default `[file]` is the behaviour before this option.
- A directory or glob locator is legal when it covers at least one tracked file that is present on
  disk: an untracked directory, a path with no tracked file below it, and a glob matching nothing
  are reported as missing, and a staged deletion of every covered file leaves nothing covered.
- A locator of a kind that `locator_kinds` does not declare is reported (`locator-kind-undeclared`),
  naming the option. A pin (`@sha256:`) on a directory or glob whose kind `pinnable` does not
  declare is reported (`locator-kind-unpinnable`), naming that option. A scope (`#...`) applies to
  one file and is reported unresolved on a directory; on a glob it is a malformed locator.
- A `pinnable` kind not in `locator_kinds`, an empty list, an unknown kind, and either option on any
  other rule are load errors: each would be a silent no-op or a locator that is always reported.

**Drift.** An unpinned directory or glob drifts on the newest commit among the files it covers now:
the record is behind when that commit is strictly after the commit that last touched the
`Realized-by` line, exactly as for one file, including `drift_grace_days`. A pinned one drifts when
its pin differs from the current one, with no file-based grace window (as for a scoped pin; only a
declared audit date holds it back).

**The pin.** The pin of a directory or glob is the lowercase hex SHA-256 of one line per covered
file, sorted by path, each `<path>` then a tab then the lowercase hex SHA-256 of the file's raw
bytes then `\n`. It moves when a covered file's content changes, a file is added, removed or moved
into or out of the set, and not when any other file changes. `urzua explain <directory-or-glob>`
prints `coverage`: the kind, the covered files, the hash and, when `pinnable` allows the kind, the
`pin` to paste; `urzua fix --rebaseline` lists the covered files of a stale pin and re-pins it
(`SPEC-8`, `SPEC-13`). A kind that is not declared in `locator_kinds` is not judged here: `explain`
says so in a notice, and drift reads the path's git history as it did before the option.

### Source back-pointers as evidence (`MILE-128`, `MILE-146`, `MILE-149`)

`embodiment.back-pointer-resolution` reads source comments as realization evidence and takes one
optional option beside its required `back_pointer_paths`.

```yaml
rules:
  embodiment.back-pointer-resolution:
    level: error
    back_pointer_paths: ["src", "tests"]
    test_paths: ["tests"]      # the test class, each entry inside a back_pointer_paths entry
```

- `Implements: ADR-12` in any file under `back_pointer_paths` is code-tier evidence for the record
  it cites. `Verifies: ADR-12` in a file under `test_paths` is test-tier evidence, which computes
  `Verified` exactly as a `test:` locator does, so a record needs no restated `test:` list. A
  `Verifies:` comment outside `test_paths` is not read, and with no `test_paths` declared none is.
  One record can be cited at both tiers.
- Both markers are read the same way: at the start of a comment line or in a trailing comment after
  code, an id list in which a note may sit between ids (`ADR-1 (why), ADR-2`).
- A `test_paths` entry that is not inside any `back_pointer_paths` entry is a load error (nothing
  there would be scanned), and one covering no tracked file is a finding. An entry containing a glob
  character (`**/*.test.*`, `crates/*/tests`) is matched as a glob, the same matcher the diff rules'
  path options use; any other entry stays a prefix. A glob names files wherever they sit, so it is
  read only among files under a `back_pointer_paths` entry, is exempt from the containment check,
  must match at least one such file (else a finding), and a glob that cannot compile is a load error.
- `embodiment.consistency` judges a record with `Embodiment` but no `Realized-by` field when a
  back-pointer cites it, computing from the back-pointers alone; the finding says so. A record
  neither cited nor carrying `Realized-by` is judged only when it states `Verified` or
  `Implemented`: that claim has no evidence of either kind, so it is reported against the computed
  `Not started`. A record stating any other value there is not judged and stays unexamined in the
  census. `urzua fix` repairs the cited records only.

`unread_markers: report` belongs to `embodiment.back-pointer-resolution` and `embodiment.back-pointer-decision-accepted` (any other rule refuses it at load). A marker line naming an id it cannot read (`Implements: (ADR-12)`) is, undeclared, an `info` notice listing the count and at most 20 `file:line` entries; with the option it is a finding at the rule's level. The rule's `ignore_marker` excuses such a line either way (`ADR-101`).

`test_paths` belongs to `embodiment.back-pointer-resolution` and to `embodiment.locator-on-back-pointer-path`
(below); on any other rule it is the usual option-on-a-rule-that-does-not-take-it load error.

### Source comments that cite a record: `code.dangling-bug-reference` (`MILE-108`, `RFC-41`)

An opt-in rule, the mirror of `embodiment.locator-exists`: a source comment citing a record id is a
claim that the record exists, and one whose id resolves to no record is an error. It declares its own
paths, as `embodiment.back-pointer-decision-accepted` does, so it does not depend on the back-pointer
rules being on.

```yaml
rules:
  code.dangling-bug-reference:
    level: error
    back_pointer_paths: ["rust", "scripts"]   # path prefixes, as for the back-pointer rules
    extensions: ["rs", "sh", "py"]            # required: no language is compiled in
    code_comment_prefixes:                    # optional: comment leaders per extension
      sh: ["#"]
      py: ["#"]
    external_ids: ["RFC-822", "RFC-4122"]     # optional: ids that are not records
    ignore_marker: "record-id-ok"             # optional: excuses the line it is on
```

- `back_pointer_paths` and `extensions` are both required. `extensions` lists bare extensions
  (`rs`, not `.rs` or `*.rs`: a dot, a glob or a blank entry is a load error), and only a tracked file
  under a path with one of them is read, so nothing else is opened. A declared path covering no such
  file is a finding.
- `code_comment_prefixes` maps an extension of the rule's `extensions` to its comment leaders. A
  leader that opens a line or follows whitespace starts a comment (the longest leader at a position
  wins), and every id in the rest of the line counts. An extension with no entry, and a rule that
  declares none, read the leaders the back-pointer rules read (`//`, `///`, `//!`, `#`, `--`, `;`,
  `/*`, `*`, `<!--`), so declaring it changes no back-pointer evidence. A key that is not one of the
  rule's `extensions`, an empty list, or a blank, whitespace-holding or repeated leader is a load
  error; another rule declaring the option is the usual option-not-taken error (`ADR-100`).
- The record prefixes are the ones the record types declare. An id is a declared prefix, a hyphen
  and a number, standing alone; it resolves when a record of that type holds that number (compared by
  value, so `BUG-0001` is `BUG-1`). Only existence is judged: a citation of a superseded, retired or
  fixed record is not reported.
- Unless `code_comment_prefixes` declares them, a comment is read as the back-pointer rules read one: a leader (`//`, `///`, `//!`, `#`, `--`, `;`,
  `/*`, `*`, `<!--`) opening the line, or `//`, `#`, `--`, `/*`, `<!--` after whitespace following
  code, and every id in the rest of it counts. The engine reads no syntax beyond a leader, so an id in a
  string literal or a doc-comment code example after a leader is read and a string with none is not;
  the `ignore_marker` is the escape. A word holding `://` is a URL and is not read (`ADR-100`). An id run into a longer token (`ADR-12-title.md`) is a name and is not read.
- A citation `embodiment.back-pointer-resolution` already judges (an `Implements:` back-pointer, or a
  `Verifies:` one in its test class, in a file under its paths) is left to that rule while it is
  enabled, so one line is never reported twice. With that rule off, the line is this rule's.
- `external_ids` is `citation.resolution`'s option, with the same entries (`RFC-4122`,
  `PREFIX-LOW..HIGH`) and the same load errors. `ignore_marker` is the boundary rule's option (`ADR-80`),
  read by this rule alone: a marker of fewer than three characters, with no letter or digit, or that is
  or ends a record id is refused at load. A line carrying it is neither reported nor counted, the count
  is the population's `excused_lines` and an `info` notice, and a marker on a line citing no record is
  a finding.
- The population is the files read, so a run over none is distinguishable from a clean one.
  Undeclared, nothing is read. The rule's findings are kept under `check <path>` scoping, like the
  back-pointer rules'; scoping the read itself belongs to `MILE-207`.

### Root documents that cite records: `document.resolution` (`MILE-37`)

An opt-in rule for the files that are not records: a `README.md` that cites a renumbered ADR or links
to a renamed record file passed every rule, since `pointer.resolution` and `citation.resolution` read
records only. It declares the files it reads, so no document name is compiled in.

```yaml
rules:
  document.resolution:
    level: error
    documents: ["README.md", "CONTRIBUTING.md"]   # required: exact repository paths
    external_ids: ["RFC-822", "RFC-4122"]          # optional: ids that are not records
```

- `documents` is required. Each entry is one repository path, normalised at load (a prefix or glob
  names no file and reads nothing). A declared document that is not tracked and present on disk is a
  finding at the configuration, so a document that was not read never reads as a clean one. A document
  that is present but not read as text, a file that is not valid UTF-8 or a symlink (never followed), is
  counted in the population's `unreadable` and named in a warning notice with the reason.
- A record id in a document's prose (a declared prefix, a hyphen and a number, standing alone, outside
  fenced code) must resolve to a record, compared by value as `citation.resolution` compares it.
  `external_ids` is that rule's option, with the same entries and load errors.
- An inline or reference-definition link whose destination is a relative path is resolved against the
  document's own directory and must name a tracked file present on disk, or a directory holding one. A
  destination with a scheme, an absolute path (`/docs/a.md`) or only a fragment is not read; the
  fragment and query of the rest are dropped, so a heading is never judged. A destination climbing out
  of the repository does not resolve; one naming the repository root itself (`.`, `./`, `docs/..`) does.
  Code spans and fenced code are not read, and neither are HTML
  `<a href>` and `<img src>` attributes: only markdown link syntax is, so a link written in HTML is
  not judged.
- Only existence is judged, never currency: a citation of a superseded record is not reported.
- The population is the citations and links read (unit `citation`), plus one `unreadable` candidate per
  declared document that is not read as text. A citation matching `external_ids` is eligible and
  unexamined, as in `citation.resolution`. A path-scoped run reads every declared document and
  reports its findings whatever the requested paths.

### Preferring the lighter mechanism: `embodiment.locator-on-back-pointer-path` (`ADR-78` item 4, `MILE-189`)

An opt-in warning for a `Realized-by` locator on a file the back-pointer scan already reads, where an
`Implements:` or `Verifies:` comment would say the same thing. It declares its own paths, as
`embodiment.back-pointer-decision-accepted` does, so it does not depend on the other rule being on.

```yaml
rules:
  embodiment.locator-on-back-pointer-path:
    level: warn
    back_pointer_paths: ["src", "tests"]
    test_paths: ["tests"]      # optional, each entry inside a back_pointer_paths entry
```

- It flags a `code:` locator on a file under `back_pointer_paths` (an `Implements:` comment is code tier
  anywhere) and a `test:` locator on a file under `test_paths` (a `Verifies:` comment counts only there).
- It does not flag what a comment cannot say: a `spec:` locator, a `test:` locator outside `test_paths`,
  a locator with a `#scope`, or a locator with an `@sha256` pin. `Realized-by` is the only option for
  those, and for any path the comment scan cannot reach, which is why this is a nudge and not an error.
- A record whose type declares `statuses.delivery.back_pointer_evidence: false` is not flagged: a source
  comment is not evidence for that type (`ADR-84`), so the locator is the only evidence it has, and advice to
  drop it would leave the record unevidenced.
- When the file already carries the comment (an `Implements:` or `Verifies:` line citing this record), the
  message says to drop the locator, not to add the comment.
- It offers no edit action. Removing the locator before the comment exists would delete the evidence
  and leave `Embodiment` disagreeing with what is computed, and the other half of the repair is a comment in a
  source file, which no action kind addresses (`ADR-73`: an exemption with a reason, as for
  `embodiment.back-pointer-*`). The author adds the `Implements:` or `Verifies:` comment first, then
  removes the locator from `Realized-by`.
- `back_pointer_paths` is required (a load error without it); `test_paths` is optional.
- `scope: changed` is optional (`ADR-90`, `MILE-203`; see "Judging only the changed records" below).

### Judging only the changed records: `scope: changed` (`ADR-90`, `MILE-203`)

A nudge says "while you are here, do this", so it is useful only at the moment someone touches the
record. A rule that takes the `scope` option can be told to judge only the records a diff adds or changes.

```yaml
rules:
  embodiment.locator-on-back-pointer-path:
    level: info
    back_pointer_paths: ["src"]
    scope: changed
```

- `scope` is a rule option with one value, `changed`. There is no `scope: all`; omitting the option is
  that. Any other value (including a list, a number or a boolean) is a load error that names `changed`.
  A key with no value is refused like every other option.
- With the option, a rule judges (reaches a verdict on, and may report a finding for) only the records in
  the diff's changed set: added, modified or the new name of a rename, working-tree edits included. Its
  candidates are all still eligible. The others are counted in the population's `deferred_by_scope`
  (`SPEC-2`), and the report carries one `info` notice for the rule saying how many slots were not judged
  and why (`no --base`, or `unchanged since <base>`).
- On a plain `check` there is no diff, so such a rule judges none of its candidates: it is `ran`, with
  `examined` 0. `check --stdin-path` treats the proposed record as the one changed record, so the editor
  hook is where the nudge fires without `--base`. A path argument narrows further, as for every rule.
- A dependent is not changed. The diff scope's dependents (a record that cites a changed file, or shares
  an id with a changed record) are still examined by the rules that do not declare the option; for a rule
  that does, only the records the diff itself touches are judged. A change to the configuration file does
  not make a record changed.
- Which rules take it is a column of the rule table (`urzua rules` prints it as `judges`). A rule whose
  verdict on a record depends on that record alone (`one-record`) lists `scope`; today that is
  `embodiment.locator-on-back-pointer-path`. So does an `anchor-scoped` rule (`ADR-90` amendment,
  2026-11-07): it reads other records as context but reports only advisory findings anchored on a changed
  record, one finding per changed anchor; today that is `embodiment.locator-promotion-candidate`, which
  emits a finding on each changed citer of a shared locator. A cross-record rule (id collision, reference resolution,
  reciprocity, sequencing, which can leave a defect in an unchanged record that a change caused), a rule
  that already judges only the changed set (`status.transition-allowed`,
  `revision-log.version-bump-required`) and a rule that is not record-level (configuration, files, diff,
  run, directory-anchored) do not take it: declaring it is the usual "rule 'x' does not take the option
  'scope'" load error.
- `config.scope-matches-nothing` does not read `deferred_by_scope`: a rule told to wait for a diff is not a
  configuration that reaches nothing, so a plain `check` raises no warning for it, while a real
  `out_of_scope` still does. `waiver.matches-nothing` leaves a waiver on such a rule eligible and
  unexamined, because a whole-corpus run of the rule looked at almost nothing. The actions of `ADR-73` are
  unchanged.
- A rule with the option is silent on a plain `check` by design, so it cannot be a gate over the whole
  corpus. Remove the option to see the full backlog.

### Done-means items: `statuses.delivery.items` (`ADR-96`, `MILE-214`)

`statuses.delivery.items` (optional) makes a type's Done means a list of items that each name their own
evidence, and computes the `Status` from the items instead of from the record-level evidence field:

```yaml
statuses:
  delivery:
    delivered_tiers: ["Implemented", "Verified"]
    unevidenced_tiers: ["Not started"]
    not_done: ["Planned", "InProgress"]
    set_status: "Done"
    items:
      section: "Done means"            # must be a section the type requires
      clause_separator: " — "
      evidence_marker: "evidence:"
      waiver_marker: "waived:"
      partial_status: "InProgress"     # in values and in not_done
      resolving_tiers: ["Specified", "Implemented", "Verified"]   # default: delivered_tiers
      kind:                            # optional: a record declares its kind
        field: "Kind"                  # a field the type declares
        kinds:
          - {name: build}              # names nothing: the type's delivered_tiers
          - name: decision
            delivered_tiers: ["Specified", "Implemented", "Verified"]   # each also in resolving_tiers
            cited_records: success     # a cited record counts only at a `success` status of its type
      waiver_categories:
        - {name: not-applicable}
        - {name: superseded-by-decision, cite: required}
        - {name: deferred-to, cite: required, expires: required}
        - {name: process-outcome}
```

Absent, the type behaves exactly as before. Declared, the grammar of the item lines is `SPEC-6`'s, and
the engine reads only the three declared words (the separator and the two markers), never a position or a
guess. The keys are load-time errors when they would be inert or ambiguous: a `section` the type does
not declare under `sections.required`; a blank separator, marker or category name; the two markers equal
or one a prefix of the other; a `partial_status` outside `values`, outside `not_done`, or one the
type's `transitions` do not allow from a `not_done` status; a `resolving_tiers` entry that is not a
declared embodiment tier; a `delivered_tiers` entry that is not in `resolving_tiers` (the error names both lists), because no item could resolve at it; a duplicate category or one whose name holds whitespace, a parenthesis or a
comma; an `expires: required` category without `cite: required` (a deferral needs a target); and
`items` on a type whose `status.delivery-agreement` the configuration turns `off` under `rules:`,
because that rule's `DoneWithUnresolvedItems` finding is what holds a status to the items. The three
rules that judge a checklist (`status.delivery-agreement`, `status.done-items-shape`,
`status.waived-item-stale`) are on by default wherever a type declares `items` (`SPEC-2`, "Rules that
are on by default"), and a configuration that names one keeps the level it gives. A type that
declares `items` need not list the evidence field (`Realized-by` by default) in `required_fields` or
`known_fields`: the field is required only where `delivery` has no `items`, because a checklist is
judged from each item's own clause and the header field only adds to the evidence. An incomplete
declaration is refused naming the missing key (`statuses.delivery.items.partial_status` is
missing) and printing the smallest block that loads, the one `docs/reference/checklist.md` shows.

A record declares its kind (`ADR-96`, amendment of 2026-11-07): `kind.field` names the header field and
`kind.kinds` is the vocabulary. A kind's `delivered_tiers` replaces the type's for the rule that a record
needs at least one item resolved at a delivered tier, and for the delivered and partial standings, so a
`decision` kind that counts `Specified` is done when every item resolves at `Specified` or higher. A kind
that omits `delivered_tiers`, a record with no `Kind` and a type with no `kind` key all use the type's
`delivered_tiers`. `cited_records: success` reads the status of a record an item cites: a locator that
resolves to a record counts only while the record's status is one its own type declares `success`, so a
Proposed decision or a Draft spec evidences nothing; a locator that is not a record is not judged by status.
The keys are load-time errors when they would be inert: a `field` that is blank or that the type does not
declare; no `kinds`, or a name listed twice; a `delivered_tiers` entry that is not a declared embodiment tier,
that is not in `resolving_tiers` (no item could resolve at it) or that is in `unevidenced_tiers`. A `Kind`
value outside the vocabulary is reported by `status.done-items-shape` and judged as no kind.

`items.pending` (optional) lists the texts that mean an item is not yet written, in the shape and with the
matching of `statuses.pending`: a whole value (trimmed, case-insensitive) or `{pattern: "..."}`. An item whose
text matches is an unfilled placeholder: it never resolves, its evidence and waiver clauses are ignored, and
`status.done-items-shape` reports it on its line (`ADR-96`, amendment of 2026-11-08). Omitted keeps today's
behaviour. An empty list, a blank or duplicate entry and an invalid pattern are load errors.
Whole-value entries match case-insensitively, but `{pattern: ...}` entries are case-sensitive regexes, and a real
item that begins with a declared pattern is flagged too, so a pattern should be specific to the template's wording.

A dependency caps the standing (`ADR-96`, amendment of 2026-11-07): where `items` is declared and
`roadmap.pairs` names a sequencing pair, a record whose items all resolve but which has an unfinished
dependency computes `partial_status`, not `set_status`. Nothing is added to the configuration for this; a
repository that omits `items` or `roadmap.pairs` is unchanged. `sequence.status-agreement` skips a blocked
record whose `partial_status` comes from the cap (every item resolves) and emits an info notice naming the
dependency, so `partial_status` may stay listed in `statuses.progress`; a record with an unresolved item in
that status is still reported.

The standing is computed per item and per record (`SPEC-2`): an item is resolved when its evidence
clause names at least one locator, every locator exists (the `embodiment.locator-exists` test) and the
tier computed over only that item's locators is in `resolving_tiers`; it is waived when it carries a
valid waiver clause and is not resolved. `Specified` counts in `resolving_tiers`, but a record needs at
least one item resolved at a `delivered_tiers` tier to compute delivered or partial. Delivery is judged
from the items only: a record-level `Realized-by` locator never makes an opted-in record delivered,
though item locators are evidence for `Embodiment`, drift, `embodiment.locator-exists` and
`fix --rebaseline` as `Realized-by` locators are.

`items.superseded` (optional, `MILE-422`) declares the status of a delivered record whose work a later
decision replaced: `status` (a declared `success` status) and `waiver_category` (a category the type
declares under `waiver_categories`). The engine names neither. `urzua fix --apply` moves a record at a `success`
status to `status` when every item is waived with `waiver_category` and none resolves; `status.delivery-agreement`
reports, as an error no waiver silences, a record that states `status` while any item is unmet, resolved or
waived for another category, or while it has no items. The status counts as finished, so a dependent is not
blocked by it. Omitted keeps today's behaviour. It is refused at load when `status` is not in `values`, is not a
`success` status, is in `not_done`, when `waiver_category` is not declared, or when `transitions` has no edge to
it from another `success` status. A type that exempts a status from its required sections lists `Superseded`
there only deliberately: the record keeps its items.

```yaml
      items:
        superseded: {status: "Superseded", waiver_category: "superseded-by-decision"}
```

### Sticky Embodiment states (`MILE-148`)

Some `Embodiment` values are a human's decision that no evidence can reproduce, such as
`Deprecated` or `Inactive`. The repository declares them; the engine names none.

```yaml
rules:
  embodiment.consistency:
    level: warn
    sticky_states: [Deprecated, Inactive]
```

- A record stating a listed value is examined (it counts in the rule's census) and produces no
  finding: neither a disagreement with the computed tier nor a `claim_max_age_days` warning, since
  a sticky state is not a verification claim. `urzua fix` does not rewrite it.
- A listed value that evidence computes (a state of the declared `embodiment` vocabulary, below) is
  a load error: it would make that tier's drift unreportable. A blank entry
  is refused like any other blank option entry.
- Omitted, every stated value is held to the computed one, as before. The option belongs to
  `embodiment.consistency` alone.

### The Embodiment vocabulary (`MILE-144`)

Which state names evidence computes to is declared, not compiled in. The top-level `embodiment` key
lists them highest tier first, with the category of evidence that lifts a record to each:

```yaml
embodiment:
  drift: Drift detected          # the alarm state; overrides every tier
  tiers:                         # highest first
    - {state: Verified, evidence: test, claims_built: true}
    - {state: Implemented, evidence: code, claims_built: true}
    - {state: Specified, evidence: spec}
  none: Not started              # no evidence at all
```

- `evidence` is `test`, `code`, `spec` or `record`: a `Realized-by` locator of that kind, or a citing source
  comment (`Verifies:` is `test`, `Implements:` is `code`). Those four category names are built into the
  engine. Any other name declares a further category (`MILE-405`, `ADR-111` item 3): with
  `- {state: Evaluated, evidence: result, claims_built: true}` a record of any type may cite
  `result:results/eval.json`, pinned like any locator (`urzua fix --pin` gives it a first pin), and a resolving one lifts the record to `Evaluated`.
  urzua reads a cited file and never runs it; editing a pinned one is drift, as for any pin. A declared name
  is a lowercase letter followed by lowercase letters, digits, `-` or `_`, and anything else is refused at
  load. A `Realized-by` or Done-means locator whose prefix neither a built-in nor a declared category names
  is `embodiment.locator-exists`' `locator-category-unknown` finding, naming the prefix, and counts as no
  evidence. `record` cites a tracked record's file by its path (`record:docs/adr/ADR-1-x.md`), and the path, in a Done-means
  item, must name a record of a declared type. No default tier uses it, so it counts only where a tier
  declares `evidence: record` (decided by the builder, accepted by the maintainer on 2026-11-17: "I'm happy with the decisions the builder made."). A `record:` locator in a `Realized-by` header must name a record of a declared type too, and `embodiment.locator-exists` reports one that does not (decided by the builder on 2026-11-17, accepted by the maintainer on 2026-11-17: "Record locator must name a real record. Yes.").
  A Done-means item whose clause is not entirely locators, or whose locator is a record identifier rather than
  a path, is told so (the identifier is not resolved to its record: decided by the builder, accepted by the maintainer on 2026-11-17: "I'm happy with the decisions the builder made."), and the message lists the categories; a cited record whose tier is not in
  `resolving_tiers` is told to add the tier to `record_types.<type>.statuses.delivery.items.resolving_tiers`, and a category no tier declares is told to declare one under `embodiment.tiers` first, since `resolving_tiers` may name only a declared tier. The first tier whose evidence exists wins,
  so the list order is the tier order.
- `claims_built: true` marks a state that says the work was built. A record in the type whose `Status`
  is not accepted cannot state one (`embodiment.requires-accepted-status`), and a record stating one
  with no `Realized-by` field and no citing back-pointer is judged (`MILE-161`).
- Omitted, the vocabulary above is used, so a repository that declares nothing is unchanged. The
  declaration is validated at load: no blank or repeated state name (across `drift`, every tier and
  `none`), at least one tier, and one tier per evidence category.
- `check`, `fix`, `status.delivery-agreement` (its `delivered_tiers` and `unevidenced_tiers` name
  states from this vocabulary other than `drift`) and `sticky_states` all read this one declaration.

### Date fields and the acceptance date (`MILE-137`)

One opt-in rule validates dates, `date.field-valid`. Which fields are dates is a rule option; the
engine names no field itself.

```yaml
rules:
  date.field-valid:
    level: error
    date_fields: [Date, Accepted-on]     # each must hold a real YYYY-MM-DD date
```

- `date_fields` (required, non-empty): a value that is not `YYYY-MM-DD`, or is not a real calendar
  date (`2026-02-30`, `2026-02-29` outside a leap year), is an error. A blank, placeholder or
  pending value is not a date value and is not examined. A missing option is a load-time error, as
  is the option on any other rule, a blank entry, and an entry that no record type declares as a
  field (it could never be examined).

`date.field-order` (`MILE-157`) compares two date fields of one record:

```yaml
rules:
  date.field-order:
    level: error
    date_order:
      - {earlier: Date, later: Accepted-on}   # `earlier` may not be later than `later`
```

- `date_order` (required, non-empty): each entry is a mapping with exactly the keys `earlier` and `later`, two distinct field names (an unknown key or a string entry is refused).
  Both must be declared (`required_fields` or `known_fields`) by one record type, which is the only
  kind of record the entry applies to; anything else is a load-time error, as is the option on any
  other rule.
- Equal dates pass. A value that is absent, blank, placeholder, pending or not a real `YYYY-MM-DD` date
  is not compared: `date.field-valid`, `field.quality` and `status.required-field-missing` own those
  states, so one defect is not reported twice. Such a slot is eligible and unexamined in the
  population.
- It adds no second notion of "a date": it reads the same field states and the same date validity as
  `date.field-valid`.

`waiver.matches-nothing` (`MILE-168`) takes no options; enable it as `waiver.matches-nothing: warn`. It
reports, on the waiver record, a waiver that is expired, names a rule this build does not have, or is
active but matches no finding of a rule that ran over the whole corpus. A path-scoped or `--base`
run, and a waiver whose target rule is off, leave a live waiver unjudged (eligible, unexamined).

There is deliberately no dedicated acceptance-date rule. The acceptance date is required on an
accepted-type status and forbidden on every other through the one mechanism for status-dependent
fields, `statuses.require` / `statuses.forbid` (`MILE-132`), with `date.field-valid` owning the
date's well-formedness:

```yaml
record_types:
  adr:
    known_fields: [Accepted-on]
    statuses:
      values: [Proposed, Accepted, Superseded, Rejected]
      success: [Accepted, Superseded]
      require: [{when: [Accepted, Superseded], fields: [Accepted-on]}]
      forbid:  [{when: [Proposed, Rejected], fields: [Accepted-on]}]
rules:
  status.required-field-missing: error   # Accepted without Accepted-on
  status.forbidden-field-present: error  # Proposed carrying Accepted-on
  date.field-valid: {level: error, date_fields: [Accepted-on]}
```

A blank or placeholder value counts as missing on the required side, and is tolerated on the
forbidden side. The integration test
`the_acceptance_date_by_status_is_expressed_with_statuses_require_forbid_and_date_field_valid`
proves this configuration produces the three findings.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-08-20 | Config moves from `urzua.yaml` at the repo root to `.urzua/config.yaml`. The tool owns templates and derived state as well as config, and templates must sit outside the corpus they describe — a template is invalid as a record by construction, so a checker discovers it and reports errors on a correct file. The alternative, an ignore list, is the ad-hoc exclusion RFC-11 and RFC-13 both reject elsewhere. | **substantive** |
> | 2026-08-20 | Split out of SPEC-1's Configuration section and expanded. | **structural** |
> | 2026-09-07 | `urzua doctor` split out into its own spec (SPEC-15). **Why:** doctor is a real, standalone feature area with its own output shape and its own bug history (BUG-4, found the same day), not merely a detail of how config is structured — folding it into SPEC-3 by default rather than by a deliberate call was exactly the kind of inconsistency MILE-77's review named. Success criterion 3 corrected to note "which rules are off" isn't actually true yet (MILE-80). | **structural** |
> | 2026-09-08 | Bumped to `0.3`. **Why:** MILE-74 decided `Author` is a required `spec` field, matching the accountability argument already applied to `adr`/`rfc` (MILE-78) -- backfilled with the real handle, not a placeholder. | **substantive** |
> | 2026-09-09 | Added the new required `Subject` field (`MILE-91`): a one-line summary of what this spec covers, readable without opening `Purpose`. | **structural** |
> | 2026-09-17 | Config moves from `.urzua/config.toml` to `.urzua/config.yaml` (`ADR-52`, shipped in the same change). The described mechanism changes, not just its rendering. | **substantive** |
> | 2026-09-17 | Documented the `rules` table: per-rule `level`, opt-in, and the two load-time errors. **Why:** `SPEC-1` listed "which checks are errors vs. warnings" as a v0 configuration surface and it was never built -- severity lived as 34 hardcoded literals in `rules.rs` with no config key at all (`MILE-80`). | **substantive** |
> | 2026-09-18 | `Status: Draft` → `Accepted`, with `Embodiment`/`Realized-by` declared. **Why:** Every command reads `.urzua/config.yaml` on every invocation, and this spec was revised again today to document the `rules` table `MILE-80` shipped. Verified against the binary before flipping rather than flipped in bulk -- `BUG-26` asked for exactly that, and it is why `SPEC-4` and `SPEC-5` are not flipped with these. | **substantive** |
> | 2026-09-18 | Criterion 3 corrected. **Why:** it still read *"not yet true today, since no per-rule enable/disable or severity config exists yet"* on the day after `MILE-80` shipped exactly that — and this record was marked `Accepted`/`Verified` in the same change, which is `BUG-26`'s own defect committed while fixing `BUG-26`. Caught by review. The `doctor` half is genuinely still unbuilt and now says so rather than being swept up with the half that shipped. | **substantive** |
> | 2026-11-03 | Bumped to `0.5`. Documented the per-type document model declaration (`identity`, `fields`, `sections`) as parsed and validated but read by no rule yet. **Why:** first slice of `MILE-98` (`RFC-33` layer 1): a record type can now declare how its parts are found, and a malformed declaration fails the load instead of being ignored. | **substantive** |
> | 2026-11-04 | Bumped to `0.7`. Documented the top-level `relation_pairs` declaration and the narrowest reading of each question `RFC-47` leaves open (global field names, no combined key, no `advisory`, fixed role set unchanged). **Why:** `MILE-122` -- reciprocity was hardcoded to one combined key, so a pair a repository declares itself, including across record types, could not be checked. | **substantive** |
> | 2026-11-04 | Bumped to `0.6`. The per-type `identity` and `fields` declarations now drive record loading: the identity pattern is compiled at load and decides a record's identifier and H1 title form (it must capture the type prefix), and `fields.from` decides how the header is read, with `prefix-lines`, `blockquote`, `bold-list` and `none` added beside `yaml-frontmatter`. **Why:** second slice of `MILE-98` (`RFC-33` layer 1, `RFC-44`): a declaration that no code reads is not the founding claim. | **substantive** |
> | 2026-11-04 | Bumped to `0.8`. Documented `sections.required` (with the `y-statement` and `table-min-rows` shapes) and `sections.exempt_statuses`, now read by `section.required` and `section.shape`; `sections` is no longer read by no rule. **Why:** `MILE-4`, `MILE-5`, `MILE-7` and `MILE-121` -- the declared `sections` model from `MILE-98` had no reader. | **substantive** |
> | 2026-11-04 | `Embodiment` recomputed by `urzua fix`: `Drift detected`. **Why:** every file named in `Realized-by` has changed since this line was last verified, and this pass did not re-verify it, so the record states the drift instead of a stale `Verified`; the Decision is unchanged. | **substantive** |
> | 2026-11-04 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-core/src/config.rs, test:rust/crates/urzua-core/src/config.rs` -- stated `Verified` disagreed with the computed value. | **structural** |
> | 2026-11-04 | Bumped to `0.8`. Documented the per-type `statuses` declaration: the status vocabulary, terminal success and failure statuses, fields required or forbidden at a status, and the type's own pending vocabulary. **Why:** `MILE-132` Phase 0: which statuses a type has is repository configuration, not engine policy (`BUG-59`), and the pending vocabulary (`BUG-65`) and finished-status lists (`BUG-178`) were compiled in or hand-copied. | **substantive** |
> | 2026-11-04 | Bumped to `0.9`. Documented the `drift_grace_days` and `claim_max_age_days` options of `embodiment.consistency` and the `@sha256:` locator pin. **Why:** `MILE-129` -- all three opt-in and off by default, so drift can be pinned to content, held back for a fresh change, and an old claim flagged. | **substantive** |
> | 2026-11-04 | Bumped to `0.11`. Documented the `date_fields`, `acceptance_field` and `accepted_statuses` options of the new opt-in `date.field-valid` and `date.acceptance-by-status` rules. **Why:** `MILE-137` Phase 0: which fields are dates and which is the acceptance date are repository configuration, read from rule options (the `fields` declaration names no field types) and from the declared `statuses.success`. | **substantive** |
> | 2026-11-04 | Bumped to `0.10`. Documented the `field_levels` option of `field.quality`, `field.pending` and `status.required-field-missing`. **Why:** `MILE-140` -- severity set per field within one rule, so a missing `Deciders` on an accepted record can be an error while a missing `Reviewers` is a warning. Off unless written. | **substantive** |
> | 2026-11-04 | Bumped to `0.12`. Removed the `acceptance_field` option and the `date.acceptance-by-status` rule from the date section; the acceptance date is now documented as a `statuses.require` / `statuses.forbid` declaration plus `date.field-valid`. `accepted_statuses` stays, owned by `embodiment.back-pointer-decision-accepted`. **Why:** maintainer decision of 2026-11-04 (`MILE-137`): one mechanism for status-dependent fields, not two that could disagree. | **substantive** |
> | 2026-11-04 | Bumped to `0.13`. A type's `statuses` declaration gains an optional `implementable` list: the statuses at which implementation of the record is permitted, validated as a subset of `values`. `embodiment.back-pointer-decision-accepted` judges a back-pointer against it, falling back to the rule's `accepted_statuses`. **Why:** the engine holds no type knowledge, so terminal success cannot stand for "implementation allowed" (maintainer decision of 2026-11-04, `MILE-133`). | **substantive** |
> | 2026-11-04 | Bumped to `0.14`. A type's `statuses` declaration gains an optional `claim_retained` list: statuses reached only after acceptance (such as `Superseded`) that may still carry an `Implemented` or `Verified` claim, validated as a subset of `values`. **Why:** maintainer decision of 2026-11-04, `MILE-138`: a superseded record's embodiment claim stays true history. | **substantive** |
> | 2026-11-04 | Bumped to `0.15`. Documented the top-level `fail_on` key (`error` or `warning`, default `error`) and `urzua check --fail-on`. **Why:** `MILE-145` -- warnings could never fail a build, so a repository at zero warnings had nothing to keep it there. | **substantive** |
> | 2026-11-04 | Bumped to `0.16`. Documented the optional `external_ids` option of `citation.resolution`: exact ids or inclusive numeric ranges under a declared record prefix that are skipped (counted out of scope) instead of resolved. **Why:** `MILE-156` -- a public standard number such as `RFC-4122` shares a record prefix and was reported as a dangling citation, with no way to say it is not ours. | **substantive** |
> | 2026-11-04 | Bumped to `0.17`. `statuses.require` counts a value in the type's declared `pending` vocabulary as missing, the same list `field.pending` reads. **Why:** `MILE-153` -- an Accepted record whose required field read `Unknown` passed; the vocabulary is declared once, in configuration. | **substantive** |
> | 2026-11-04 | Bumped to `0.18`. Documented the per-type `exclude_files` declaration: bare file names directly in a type's `dir` that are not its records, excluded from every rule's population and from `filename.identity-pattern`'s census. **Why:** `MILE-150` and `BUG-183` -- a `README.md` in a record directory was read as a record and failed every rule, with no way to say it is not one. | **substantive** |
> | 2026-11-04 | Bumped to `0.NEXT`. A relation pair may declare `provisional: {statuses, level}`: an unechoed claim from a claimant at one of those statuses is reported at the provisional level (default `warn`), any other claimant at the rule's level. **Why:** `MILE-154` / `MILE-127` -- one severity for a claim from a Proposed record and a broken accepted claim was either too loud or too quiet. Off unless written. | **substantive** |
> | 2026-11-04 | Bumped to `0.20`. Documented the `test_paths` option of `embodiment.back-pointer-resolution` and what source back-pointers compute: `Implements:` is code tier, `Verifies:` in a declared test file is test tier, and a record with no `Realized-by` field that a back-pointer cites is judged on that evidence. **Why:** `MILE-146` and `MILE-149` -- a record whose tests cite it should compute `Verified` without a hand-maintained `test:` list, and a field added only to make a checker look is restated evidence. | **substantive** |
> | 2026-11-04 | Bumped to `0.21`. A relation pair may declare `provisional: {statuses, level}`: an unechoed claim from a claimant at one of those statuses is reported at the provisional level (default `warn`), any other claimant at the rule's level. **Why:** `MILE-154` / `MILE-127` -- one severity for a claim from a Proposed record and a broken accepted claim was either too loud or too quiet. Off unless written. | **substantive** |
> | 2026-11-04 | Bumped to `0.21`. A relation pair may declare `types`, the record types that carry it; a claim to a type outside the list is out of scope instead of an unechoed claim. **Why:** `MILE-155` -- a pair is global, so a claim to a type that cannot carry the inverse field could only error. Off unless written. | **substantive** |
> | 2026-11-04 | Bumped to `0.22`. Documented the `sticky_states` option of `embodiment.consistency`: `Embodiment` values a human sets that no evidence computes are declared in configuration, are not reported as drift, and may not name a computed tier. **Why:** `MILE-148` -- the set of sticky states is repository vocabulary, not engine policy. | **substantive** |
> | 2026-11-04 | Bumped to `0.23`. Noted that `urzua new` numbers, names and titles a record by the type's declared `identity`. **Why:** `MILE-151` -- the generator must read the grammar the checker reads. | **substantive** |
> | 2026-11-04 | Bumped to `0.24`. The diff rules' `source_paths`, `application_paths` and `exclude_paths` entries may be globs, and `exclude_paths` now also narrows `diff.source-requires-record`. **Why:** `MILE-158` -- an exclusion and a pattern are needed to state "all source except tests". Prefix-only configurations behave as before. | **substantive** |
> | 2026-11-04 | Bumped to `0.25`. Documented the `reference_sections` option of the new opt-in `citation.path-exists` rule: the headings whose backtick-quoted repository paths must exist in the working tree. **Why:** `MILE-143` -- a cited path that no longer exists was never checked; where references live is repository configuration. | **substantive** |
> | 2026-11-04 | Bumped to `0.26`. Documented the opt-in `date.field-order` rule and its `date_order` option (`Earlier <= Later`). **Why:** `MILE-157` -- a record accepted before it was written passed, since no rule compared two date fields; `date.field-valid` still owns well-formedness. | **substantive** |
> | 2026-11-04 | Bumped to `0.27`. `y-statement` strips a leading `>` blockquote marker from each line before phrase matching, so a phrase wrapped across quoted lines is found. **Why:** `BUG-181`. | **substantive** |
> | 2026-11-04 | Bumped to `0.28`. Documented the `indexes` entry shape of `index.freshness`: multi-line `format`, `{file}` in place of `{id}`, `{title}` without the id, and regeneration with `urzua index`. **Why:** `MILE-152` -- a YAML or link-list index could not be declared, and nothing regenerated one. | **substantive** |
> | 2026-11-04 | Bumped to `0.29`. An `exclude_files` entry that matches no file directly in the type's `dir` is reported as a `type.dir-matches-nothing` warning. **Why:** `MILE-150` -- an exclusion that silently does nothing hides a renamed or removed file and violates the no-silent-no-op principle. | **substantive** |
> | 2026-11-04 | Bumped to `0.30`. `date_order` entries are mappings `{earlier, later}` instead of an `Earlier <= Later` string; a relation pair's `types` scoping counts a claim to an uncarried type as eligible and unexamined, not out of scope. **Why:** `ADR-64` (structured in, structured out) for `MILE-157`, and `MILE-155` -- a legitimate cross-type claim is not a configuration the tool cannot reach. | **substantive** |
> | 2026-11-04 | Bumped to `0.31`. Documented the optional `skip_tables` option of `citation.path-exists` (markers naming tables whose rows are history and are not read; empty by default), and that a declared `external_ids` citation is counted eligible and unexamined, not out of scope. **Why:** `MILE-143` -- a revision log under `## References` names paths as they were; `BUG-186` -- a declared external id was reported by `config.scope-matches-nothing` as a misconfiguration. | **substantive** |
> | 2026-11-04 | Bumped to `0.32`. Removed the `blockquote` and `bold-list` header shapes: `header_shape` defaults to and accepts only `yaml-frontmatter` and `none`, `fields.from: blockquote` and `bold-list` fail the load naming the form, and the `header_layout` option is gone. **Why:** `MILE-85` (maintainer decision of 2026-11-04: full cleanup at switchover; resolves `BUG-184`). | **substantive** |
> | 2026-11-04 | Bumped to `0.33`. Documented the opt-in `waiver.matches-nothing` rule (no options). **Why:** `MILE-168` -- a stale or expired waiver stayed on file silently. | **substantive** |
> | 2026-11-04 | Bumped to `0.34`. Added the per-type `revision_log` declaration (`marker` or `heading`, default the marker `**Revision log**`), matched as the opening line and never by containing the text; `citation.path-exists`'s `skip_tables` marker list became the boolean `skip_revision_log`, which skips the declared revision log (the list was unreleased). **Why:** `MILE-167` -- a hardcoded literal contradicted `ADR-64`, and prose containing it made the parser read the wrong table. | **substantive** |
> | 2026-11-04 | Bumped to `0.35`. A record exempted by `sections.exempt_statuses` is counted eligible and unexamined, not out of scope. **Why:** `BUG-187` -- the exemption is a declared input, and `config.scope-matches-nothing` warned that the rule could not reach it. | **substantive** |
> | 2026-11-04 | Bumped to `0.36`. `test_paths` accepts globs as well as prefixes, matched by the diff rules' glob matcher. **Why:** `MILE-160` -- test files named by suffix cannot be named by a prefix list. | **substantive** |
> | 2026-11-04 | Bumped to `0.37`. Documented that `embodiment.consistency` reports a record stating `Verified` or `Implemented` with no `Realized-by` field and no citing back-pointer. **Why:** `MILE-161` -- a claim with no evidence passed silently. | **substantive** |
> | 2026-11-04 | Bumped to `0.38`. Documented `drift_audit_field` of `embodiment.consistency`: the `drift_grace_days` window counts from a declared last-audit date on the record when present, else from the cited file's last change; a malformed date is reported. **Why:** `MILE-166` -- a file changes for reasons unrelated to its evidence, so its last change mis-dates the audit. | **substantive** |
> | 2026-11-04 | Bumped to `0.39`. `statuses.pending` accepts the structured pattern entry `{pattern: "..."}` beside whole values, for a placeholder family; an invalid, blank or repeated pattern is a load error. **Why:** `MILE-162` -- an exact-value list needs an entry per variant and misses the next one. | **substantive** |
> | 2026-11-04 | Bumped to `0.40`. Removed the `Last-audited: 2026-11-04` field from this spec's header. **Why:** it was added only to exercise `MILE-166` and no audit took place, so it attested to something that did not happen; the `Last-audited` declaration and `drift_audit_field` in the configuration are unchanged. | **structural** |
> | 2026-11-04 | Bumped to `0.41`. A pair's `provisional` takes an optional `acknowledged_by` field: a provisional claim whose peer names the claimant in it is settled. **Why:** `MILE-163` -- a peer records the acknowledgement of a pending claim under a field of its own naming. | **substantive** |
> | 2026-11-04 | Bumped to `0.42`. An index `format` may use `{Field}` placeholders naming a declared header field (`{Status}`, `{Date}`), filled from and checked against the record; a placeholder naming no declared field of the type fails the config load. **Why:** `MILE-164` -- real indexes list status and date beside the title, and a misspelled column would otherwise silently compare nothing. | **substantive** |
> | 2026-11-04 | Bumped to `0.43`. `sections.required` entries take `aliases` (other headings satisfying the requirement, disclosed as an info notice per alias) and `preamble: true` (a `y-statement` with a `marker` read from the text before the first `##` when its section is absent). **Why:** `MILE-165` -- adopter records name a section differently or carry the Y-statement in the preamble. | **substantive** |
> | 2026-11-04 | Bumped to `0.44`. `citation.resolution` takes the optional `skip_revision_log` option, with the meaning it has for `citation.path-exists`. **Why:** `MILE-156` -- revision logs are append-only history, so an id they cite as it was must not be reported or rewritten. | **substantive** |
> | 2026-11-04 | Bumped to `0.45`. `field.pending` takes the optional `pending_until_required` option, off unless declared `true`: a pending value in a field the type's `statuses.require` ties to certain statuses is not reported before the record reaches one of them, and the skipped slot stays eligible and unexamined. **Why:** `MILE-169` -- a placeholder `Regression-test` is legitimate on an `Open` bug and a gap on a `Fixed` one; `status.required-field-missing` already judges the latter. | **substantive** |
> | 2026-11-04 | Bumped to `0.46`. Documented the opt-in `citation.issue-exists` rule and its structured `issue_refs` option (`snapshot`, `repository`, `forms: [number, url]`); `reference_sections` and `skip_revision_log` are also accepted by it. **Why:** `MILE-143` -- the issue and pull request half; `SPEC-1` documents the `urzua refs refresh` command that writes the snapshot. | **substantive** |
> | 2026-11-04 | Bumped to `0.47`. A type's `revision_log` takes `required: true\|false` (default `true`), which `urzua fix --apply` reads; it may stand alone. **Why:** `MILE-159` -- records without a revision log section could never be written by `fix --apply`. | **substantive** |
> | 2026-11-04 | Bumped to `0.48`. A type's `statuses` declaration gains an optional `delivery` mapping (`delivered_tiers`, `unevidenced_tiers`, `not_done`, `set_status`), validated at load, and the opt-in rule `status.delivery-agreement` reads it. This repository declares it on `milestone`, which now knows `Realized-by`, and its `implementable` list gains `Done`. **Why:** `MILE-183` -- no rule compared a stated `Status` with delivery evidence, so about thirty built milestones read `Planned`; the mapping is the type's declaration, not engine policy. | **substantive** |
> | 2026-11-04 | Bumped to `0.49`. `citation.issue-exists`'s `issue_refs` takes the optional `fields` list of header field names to read for citations, off unless declared, validated against the types' declared fields. **Why:** `MILE-184` -- a wrong number in a header field such as a BUG's `Found-in` went unchecked. | **substantive** |
> | 2026-11-04 | Bumped to `0.50`. `relation_fields` takes `date` and `author`, the fields `urzua new` fills with today's date and the author, defaulting to `Date` and `Author`. **Why:** `MILE-176` -- `new` named them by literal, so a type calling them `Created` and `Owner` got `null`. | **substantive** |
> | 2026-11-04 | Bumped to `0.51`. A field named under `relation_fields.date` or `relation_fields.author` must be in the type's `required_fields` or `known_fields`, reported by `config.relation-field-not-known` as the four relation roles already were. Which rules accept which options is declared on the rule's table entry, not in a list of owners in the config loader; the load errors are unchanged. **Why:** `MILE-176` left the two new fields unchecked, and `MILE-171` moved option ownership to the rule table. | **substantive** |
> | 2026-11-04 | Bumped to `0.52`. No change to the option reference. The `RuleSetting` option set is one definition (`accepted_statuses` now carries the `serde(default)` its siblings did), and a rule reads its options as a typed value. An option that is declared in the option tables but not accepted by the struct, or the reverse, fails a test. **Why:** `MILE-174` -- the set was defined four times, so a new option could be silently ignored. | **structural** |
> | 2026-11-04 | Bumped to `0.53`. Documented the per-type `extra_dirs` declaration: further directories of one type, one identity namespace with `dir`; duplicate and shared directories are load errors. **Why:** `MILE-130` -- a prefix may not be shared (`BUG-173`), which left monorepo, archive and mid-migration layouts with no correct configuration. | **substantive** |
> | 2026-11-04 | Bumped to `0.54`. Documented the top-level `embodiment` declaration: the drift state, the tiers in order with the evidence category and `claims_built` flag of each, and the no-evidence state; it replaces the state names compiled into `compute`, `fix` and the consistency rules, and `sticky_states` and `statuses.delivery` are validated against it. Omitted, the built-in vocabulary applies. **Why:** `MILE-144` -- the Embodiment vocabulary was hardcoded in three places, against `ADR-64`. | **substantive** |
> | 2026-11-04 | Bumped to `0.55`. `sections.depth` now drives the section reading: a type declaring `depth: 2` has its `###` headings parsed as sections nested under their `##`, and a required section may declare `level` and `under` to be asked for one. A type declaring no `level` is read as before. **Why:** `MILE-98` -- this repository's own `###` headings were invisible to the section rules and a corpus that checks a considered option's subsection needs `###` to be checked at all. | **substantive** |
> | 2026-11-04 | Bumped to `0.56`. Documented the per-type `companion_fields` declaration: a list of pairs of relation role keys (`status`, `embodiment_state`, `embodiment_locator`, `supersession`) whose fields the type declares together, resolved through `relation_fields`; an entry that is not two distinct role keys is refused at load, and `config.companion-declaration-missing` reports a pair the type declares one half of or neither. **Why:** `BUG-41` -- the one companion pair checked was hardcoded. | **substantive** |
> | 2026-11-04 | Bumped to `0.57`. A type's `statuses` declaration gains `initial` and `transitions`, its lifecycle graph, validated at load, read by the new opt-in rules `status.transition-allowed` (needs `--base`) and `status.unreachable-state`. The `embodiment` declaration must mark at least one tier `claims_built`. **Why:** `MILE-144`, `ADR-72`. | **substantive** |
> | 2026-11-04 | Bumped to `0.58`. Documented the optional `non_reference_field` option of `citation.resolution`: a header field listing the exact ids a record names without citing as a reference, set aside in that record only, with a finding for a declared id never cited and for a malformed entry, a load error for a field that is unknown or a pointer, narrative or relation-role field, and an aggregated Info notice for ids that now match a real record. **Why:** `BUG-190`, decided by `ADR-75`. | **substantive** |
> | 2026-11-04 | Bumped to `0.59`. Documented the `field.quality` option `template_placeholders`: off unless declared `true`, it reads a required field whose value is identical after trimming to its type's template text for that field (`.urzua/templates/<type>.md`) as a placeholder, in place of the compiled-in placeholder tokens. **Why:** `BUG-22`, maintainer decision of 2026-11-04: a token list transcribed from one repository's templates protects no other corpus. | **substantive** |
> | 2026-11-04 | Bumped to `0.60`. Documented `acyclic` on a `relation_pairs` entry and the rules `sequence.cycle` and `sequence.unresolved-blocker` that read it, with the readings `ADR-76` decides for each question `RFC-48` leaves open, including that a written `Blocks` is an edge and that `sequence.unresolved-blocker` yields to enabled pointer rules. Enabling either rule with no acyclic pair is a load error. This repository declares the `sequencing` pair (`Depends-on` / `Blocks`). **Why:** `MILE-27` -- the declared sequencing relation with cycle detection. | **substantive** |
> | 2026-11-04 | Bumped to `0.61`. Documented the `revision_log.version_bump` declaration: a field name and a list of change classes whose added revision-log rows require that field to change, read by `revision-log.version-bump-required`. **Why:** `BUG-51`, maintainer decision of 2026-11-04; `SPEC-18` requires a `Version` bump with every substantive or structural entry and nothing checked it. Off for every type unless declared. | **substantive** |
> | 2026-11-04 | Bumped to `0.62`. Documented scoped evidence pins: the locator grammar and parse order, the hashed bytes, the top-level `locator_resolvers` declaration (`start`, `end`, `leading`, `container`, `member`, `trait_container`), the five end kinds, resolution and its failure reasons, with normative test vectors. **Why:** `MILE-185` / `ADR-74` -- a pin on a volatile file went stale on edits unrelated to its decision; resolvers are repository configuration, not engine knowledge. | **substantive** |
> | 2026-11-05 | Bumped to `0.63`. Documented the drift rule for a scoped pin: no file-based grace window, an audit date still applies, and a scope without a pin is judged on the whole file. **Why:** `MILE-185` / `ADR-74` point 8. | **substantive** |
> | 2026-11-05 | Bumped to `0.64`. Clarified that an unpinned scope that does not resolve is reported by `embodiment.locator-exists` while drift is still judged on the whole file, and that a commit anchor is not judged for drift. **Why:** review of `MILE-185` part 2, reconciling `ADR-74` points 6 and 8. | **substantive** |
> | 2026-11-05 | Bumped to `0.65`. Realized-by names the implementing code and tests, ready for `Shipped` (`MILE-7`). **Why:** the maintainer approved moving this spec to `Shipped`, which requires `Embodiment` and `Realized-by`. | **structural** |
> | 2026-11-05 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-core/src/config.rs, test:rust/crates/urzua-cli/tests/own_config_integration.rs, test:rust/crates/urzua-cli/tests/field_levels_integration.rs` -- stated `Drift detected` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-05 | Bumped to `0.66`. Status changed from Accepted to Shipped. **Why:** Maintainer decision, 2026-11-05: its Realized-by evidence computes Verified and an independent review judged it sound. | **substantive** |
> | 2026-11-05 | Bumped to `0.67`. Documented that `status.transition-allowed` matches a renamed record to its merge-base copy by `Stable-Id`. **Why:** `BUG-191` -- a rename read as a deletion plus an addition, so the record was judged as new. | **substantive** |
> | 2026-11-05 | Bumped to `0.68`. Documented the per-type `role: suppression` declaration: the engine reads which type suppresses findings from it instead of the type name `waiver`; at most one type declares it; the type named `waiver` is the suppression type only when no type declares the role. **Why:** `BUG-74`, maintainer decision of 2026-11-05 -- the literal made suppression silently absent for a corpus that named its exception record anything else. | **substantive** |
> | 2026-11-05 | Bumped to `0.69`. Documented `effective_requires` on the suppression type: the fields a suppression must carry before it takes effect. A waiver missing one, or holding a blank, placeholder or pending value (the type's `statuses.pending` vocabulary when declared), suppresses nothing; its target finding is reported again and `waiver.matches-nothing` reports the waiver as `waiver-ineffective`. Omitted, behaviour is unchanged. Refused at load on a type without `role: suppression`, when empty, blank or repeated, or naming a field the type does not declare. **Why:** `BUG-177`, maintainer decision of 2026-11-05. | **substantive** |
> | 2026-11-05 | Bumped to `0.70`. Documented that a type's `revision_log.required` also decides whether `revision-log.change-class-required` reports a record with no revision-log section. **Why:** `BUG-50` -- a record could leave the rule's scope by losing one line, and absence was indistinguishable from compliance; the rule reports it only for a type that declares `required: true`, so a configuration that never declared `revision_log` is unchanged. | **substantive** |
> | 2026-11-05 | Bumped to `0.71`. A type's declared `identity` also decides how its H1 id is read: the `prefix` capture and a number, with a title that does not match reported as carrying no id. **Why:** `BUG-32`, maintainer decision 2026-11-05. | **substantive** |
> | 2026-11-05 | Bumped to `0.72`. A `dir` or `extra_dirs` entry not in canonical form (`./docs/adr`, `docs/adr/`, `docs//adr`) is a config load error (exit 2) that names the canonical spelling, where it used to parse and match nothing. **Why:** `BUG-168`, maintainer decision 2026-11-05. | **substantive** |
> | 2026-11-05 | Bumped to `0.73`. Documented declared boundaries for `boundary.published-path-reference`: the `boundaries` option (`paths`, `kind`, `reason`, `severity`, `exclude`) and `ignore_marker`, the prohibitions each kind carries, the boundary's severity as the level of its findings, `published_paths` read as a published boundary (not deprecated, and now a prefix-or-glob list), the published skip in the evidence collector, and the three reported states (an unused `exclude`, an unused marker, an uncovered path). **Why:** `MILE-125`, `ADR-80`. | **substantive** |
> | 2026-11-05 | Bumped to `0.74`. Documents the top-level `override_log` declaration and `override.unreviewed`: the log's table format, what "reviewed" means (a named person, not a blank, placeholder or declared pending value), that a declared log which does not exist is reported, and the load errors. **Why:** `MILE-188`, `ADR-78` item 1. | **substantive** |
> | 2026-11-05 | Bumped to `0.75`. Documents `embodiment.locator-on-back-pointer-path` and its `back_pointer_paths` and `test_paths` options: what it flags, what a comment cannot say and it therefore leaves, and that it offers no edit action (an exemption, as for the back-pointer rules). **Why:** `MILE-189`, `ADR-78` item 4. | **substantive** |
> | 2026-11-05 | Bumped to `0.76`. `fail_on` names `urzua audit` as an alias of `check`. **Why:** `MILE-190`, `ADR-79`. | **structural** |
> | 2026-11-05 | Bumped to `0.77`. Added "Supported schema versions": the window of `N` and `N-1`, the table of releases, the in-memory upgrade and `config.schema-version-outdated`, the structured out-of-window error, `urzua migrate config`, what version 1 was and what its upgrade does (a type that omits `header_shape` is refused, not silently moved from `blockquote` to `yaml-frontmatter`), and the rule for when a bump is required. The open question about a version field is answered. **Why:** `ADR-77` / `MILE-34` -- a config on an older schema version was rejected with a bare equality error and no path forward. | **substantive** |
> | 2026-11-05 | Bumped to `0.78`. A type's `statuses` declaration gains `progress` (statuses that claim work advanced) and `blocked` (written waiting statuses, opt-in), and a top-level `roadmap.pairs` names the sequencing pairs the derived `blocked` value reads. The opt-in rule `sequence.status-agreement` reports a blocked record that states a `progress` status, and a written blocked status while nothing blocks the record; a progress-status record with an unresolved or unreadable dependency is counted unreadable even when the type writes no blocked status. **Why:** `MILE-144`, decided in `ADR-83` (maintainer decision, 2026-11-05: `Blocked` is derived only, per `RFC-48`). | **substantive** |
> | 2026-11-05 | Bumped to `0.79`. A top-level `roadmap: {pairs, group_by}` names the `relation_pairs` entries that are dependencies and the header fields `urzua roadmap` groups by, validated at load. **Why:** `MILE-182`, decided in `ADR-82`: one graph over the declared sequencing pairs, with the pairs declared because an `acyclic` containment pair is not a dependency. | **substantive** |
> | 2026-11-05 | Bumped to `0.80`. Documented the `locator_kinds` and `pinnable` options of `embodiment.locator-exists`: a `Realized-by` locator may name a directory or glob when the repository declares that kind, a directory or glob is legal when it covers a tracked file, its drift uses the newest commit among the files it covers, its pin hashes the sorted (path, file content hash) list, `explain` shows the files, and an undeclared kind is a finding naming the option. Both options default to `[file]`. **Why:** `BUG-176` -- maintainer decision, 2026-11-05: which locator kinds are legal, and which can be pinned, is configuration. | **substantive** |
> | 2026-11-05 | Bumped to `0.81`. Documented the decision gate options of `diff.source-requires-record` (`decision_types`, `fix_types`, `link_fields`) and their load-time validation. **Why:** `MILE-133`, maintainer decision 2026-11-05. | **substantive** |
> | 2026-11-05 | Bumped to `0.82`. A resolver's `member` may be a list of entries, each with its own `start` and `end`, tried together (a Rust method ends `brace_balanced`, a struct field `indent`); a `container` may match a `struct` as well as an `impl`, so `Type::field` is addressable. A single mapping is read as before. Vectors 21-24 added. **Why:** `ADR-74` made the symbol the scope, but its `member` could name only an `fn`, so a decision about one struct field could pin only a line range, which shifts when anything is inserted above it; the declared resolver now reaches the field, with no language knowledge in the engine (`ADR-74` point 5: a member declares its own start pattern and end kind from the closed set). | **substantive** |
> | 2026-11-05 | Bumped to `0.83`. Documents the `closes` and `strict` options of `claim.status-agreement`: a changeset fragment lists the records it closes in a one-line frontmatter key, each id must resolve (`claim.id-unresolved`) and be at a terminal status its own type declares, a block list or malformed value is `claim.field-malformed`, `strict` makes a fragment without the key a finding, and a file with no frontmatter is out of scope and disclosed, except that under `strict` an unterminated `---` fence or a blank line before the opening fence is `claim.field-malformed`. **Why:** `BUG-66`, decided by `ADR-85`; the fence case because the pinned release tool rejects both. | **substantive** |
> | 2026-11-05 | Bumped to `0.84`. Documented `permanent` on the suppression type: per rule, a suppression without `Expires` takes effect only under a declared category and, where the category requires it, a resolving citation; declaring it closes permanence for unlisted rules; the load-time validation. **Why:** `MILE-193` / `ADR-86`. | **substantive** |
> | 2026-11-05 | Bumped to `0.84`. Documents the top-level `block_on: introduced \| all` key for the editor hook: `introduced` is the default and what an absent key means, `all` blocks on any error in the edited record, any other value is a load error. **Why:** `MILE-195`, `ADR-78` amendment of 2026-11-05. | **substantive** |
> | 2026-11-05 | Bumped to `0.85`. `info` is a rule level and a `field_levels` level and a boundary `severity` (`ADR-87`, `MILE-194`): findings are reported and counted, never `blocking`, never fail `fail_on`, and a rule set to `info` caps every declared severity at `info`. `fail_on: info` and every other unrecognised level are refused at load, the level message listing `off`, `info`, `warn` and `error`. **Why:** `MILE-194` builds `ADR-87`. | **substantive** |
> | 2026-11-05 | Bumped to `0.86`. Documented `permanent` on the suppression type: per rule, a suppression without `Expires` takes effect only under a declared category and, where the category requires it, a resolving citation; declaring it closes permanence for unlisted rules; the load-time validation. **Why:** `MILE-193` / `ADR-86`. | **substantive** |
> | 2026-11-05 | Bumped to `0.87`. `statuses.delivery` documented as applying to any record type, with the optional `back_pointer_evidence` key (default `true`, today's reading; `false` holds the type to its declared evidence field alone), an `unevidenced_tiers` that may be empty, the waiver for a deliberately open record with evidence, and the load error for a type without its evidence field. **Why:** `ADR-84`, accepted by the maintainer on 2026-11-05. | **substantive** |
> | 2026-11-05 | Bumped to `0.88`. `roadmap.pairs` also sets what `sequence.cycle` reads as one graph: a loop that uses an edge of each of two declared pairs is reported, and an `acyclic` pair not named, or an absent `roadmap.pairs`, keeps the per-pair reading. The load-time check that each named pair declares `acyclic: true` is what guarantees every pair in that graph is cycle-checked. **Why:** `MILE-192`, following `ADR-82` (design re-check of 2026-11-05): the roadmap saw a cross-pair loop that `check` did not. | **substantive** |
> | 2026-11-05 | Bumped to `0.89`. Records that `condition`, the record type for a fact nobody builds (`SPEC-23`), is declared in configuration alone from the primitives documented here, with no engine code that reads the name, and that a `Depends-on` resolves to it through the cross-type sequencing pair. **Why:** `MILE-187`, `RFC-48`. | **substantive** |
> | 2026-11-05 | Bumped to `0.90`. `urzua index --apply` replaces an artifact through a temporary file and a rename. **Why:** review of the CLI found the write truncated the file first. | **substantive** |
> | 2026-11-05 | Bumped to `0.91`. `closed_statuses` and `terminal_statuses` are optional once no record type needs them (every type declares `statuses`, or declares no status field); `embodiment.locator-on-back-pointer-path` no longer flags a record of a type declaring `statuses.delivery.back_pointer_evidence: false` and tells a locator whose file already carries the comment to drop the locator. **Why:** hardening review: the lists were required yet never read in a configuration where every type declares `statuses` (`BUG-178`), so they could only drift from the declared vocabulary; and the nudge told a `Fixed` bug to drop its only counted evidence, which `status.delivery-agreement` then reports. | **substantive** |
> | 2026-11-05 | Bumped to `0.92`. The compiled-in `field.pending` match reads `pending` as a whole word and ignores a path-shaped token, so `spending` and `docs/pending-settlement/x.md` are no longer pending; a type declaring `statuses.pending` is unchanged. **Why:** Phase 0 hardening from an adopter switchover -- a waiver `Scope` path containing `spending` was reported as unfinished work. | **substantive** |
> | 2026-11-05 | Bumped to `0.93`. Documents `roadmap.work_types` (`MILE-196`): the optional list of record types that are work, its effect on `urzua roadmap`, and its `roadmap: ...` load errors (an unknown, repeated or blank name, and an empty list). **Why:** `ADR-82`'s Amendment of 2026-11-05, accepted by the maintainer. | **substantive** |
> | 2026-11-05 | Bumped to `0.94`. Documents the `verb_claims` option of `claim.status-agreement` (`MILE-197`): `false` turns the closing-verb reading off so only `closes` is a claim; default `true`; a load error without `closes` (either value) or on any other rule; a notice when set without `strict`. **Why:** `ADR-88`, accepted by the maintainer. | **substantive** |
> | 2026-11-05 | Bumped to `0.95`. Documents the `scope` rule option (`scope: changed`): its one value, which rules take it (the table's `judges` column), how it composes with `--base` and `--stdin-path`, that dependents are not changed, and that `config.scope-matches-nothing` and `waiver.matches-nothing` treat a deferred slot as neither unreachable nor missing a finding. `embodiment.locator-on-back-pointer-path` takes it. **Why:** `MILE-203`, decided in `ADR-90`. | **substantive** |
> | 2026-11-06 | Bumped to `0.96`. Documents the top-level `harness` key (`adapters`, `instructions_file`, `guardrails` with `enabled` and `on_unjudged`) and `authority`: an absent key installs and enables nothing, an unknown key or guardrail and a guardrail no chosen adapter provides are reported and never skipped, `acceptance` or `protected-paths` enabled with no `authority` is a load error, and `on_unjudged: deny` refuses an agent and allows a person. **Why:** `MILE-198`, decided in `ADR-89` section 3. | **substantive** |
> | 2026-11-06 | Bumped to `0.97`. Documents the top-level `attestation` key (`identity: gh-verified \| asserted`, `require_verified`): the identity source of `fix --apply` and `fix --rebaseline --apply`, its recording in the revision row beside the actor kind, and the load errors for an unknown value, an unknown key and `require_verified` with `asserted`. **Why:** `MILE-201`, `ADR-89` section 5. | **substantive** |
> | 2026-11-06 | Bumped to `0.98`. Documents the top-level `authority` table (`deciders` groups of `logins`, `evidence` defaulting to `pr-author`, `gates` by type and status and by path) with its load errors, the local refusal of an agent's edit-tool move to a gated status or write to a gated path (final, not liftable by the override), the rule option `require_evidence`, the actors file and the accepted risk; an enabled `acceptance` or `protected-paths` guardrail with no gate of its kind is a load error. **Why:** `MILE-200`, decided in `ADR-89` section 4, accepted by the maintainer. | **substantive** |
> | 2026-11-06 | Bumped to `0.99`. The `authority` example's protected paths no longer list `scripts/hooks`, which this repository deleted. **Why:** `MILE-204`. | **substantive** |
> | 2026-11-06 | Bumped to `0.100`. States that claim ages and every date comparison use UTC. **Why:** maintainer decision of 2026-11-05: UTC everywhere. | **substantive** |
> | 2026-11-07 | Bumped to `0.101`. Documents the top-level `discovery` key (`include_untracked`, a boolean, default `false`): untracked, non-ignored record files directly under a declared directory join discovery, and an unknown key or a non-boolean value is a load error. **Why:** `MILE-206` / `ADR-92`. | **substantive** |
> | 2026-11-07 | Bumped to `0.102`. Documents the top-level `new` key (`check_open_prs`, `pull_ref_patterns`, `remote`, `fetch_timeout_seconds`, `lock_timeout_seconds`) and its load errors. **Why:** `MILE-89` / `ADR-93`. | **substantive** |
> | 2026-11-07 | Bumped to `0.103`. The rule table's `judges` column gains `anchor-scoped`, which with `one-record` is the only value that lists `scope` (`ADR-90` amendment); `embodiment.locator-promotion-candidate` is labelled with it and, under `scope: changed`, emits one finding per changed citer. **Why:** the accepted 2026-11-07 amendment to `ADR-90`, points 4 and 5. | **substantive** |
> | 2026-11-07 | Bumped to `0.104`. `date.field-valid`'s `date_fields` entries are validated at load: a blank entry or one that no record type declares is an error, as `date_order` already was. **Why:** a typo ran with no eligible slot and no notice. | **substantive** |
> | 2026-11-07 | Bumped to `0.105`. An `authority.gates` `paths` entry is normalised like `published_paths`, and one that could match nothing (`.`, a backslash) is a load error. **Why:** hardening review: `./.agent` loaded and gated nothing, for `diff.decider-required` and the `protected-paths` guardrail alike. | **substantive** |
> | 2026-11-07 | Bumped to `0.106`. A `harness.guardrails` name the build does not ship is a config load error for every command, suggesting the nearest valid name; unknown keys elsewhere in `harness` are still kept and reported. **Why:** `ADR-89` amendment of 2026-11-07, maintainer decision from the core-model review. | **substantive** |
> | 2026-11-07 | Bumped to `0.107`. The `sequence.cycle` bullet "One graph per pair" no longer says a loop across two acyclic pairs is never detected: it is reported when both pairs are named in `roadmap.pairs`. **Why:** the bullet contradicted `ADR-82`, `MILE-192` and the `roadmap.pairs` bullet below it; `ADR-76`'s matching Decision text carries a proposed amendment. | **substantive** |
> | 2026-11-07 | Bumped to `0.108`. Documents `statuses.delivery.items` (`ADR-96`, `MILE-214`): the opt-in per-item evidence for a type's Done means, its keys, its load errors and how the standing is computed from the items. **Why:** `MILE-214`, the engine of `ADR-96`; an undeclared config is unchanged. | **substantive** |
> | 2026-11-07 | Bumped to `0.109`. Documents the optional `revision_log` keys `classes`, `class_column`, `date_column` and `tool_class` (`ADR-94`, `MILE-213`): the class vocabulary, the header names of the class and date columns, and the class `urzua fix` writes, their engine defaults, and their load errors. A `\|` inside a log cell stays in its cell, and a row wider than its header is a finding when a column is declared. No `schema_version` bump. **Why:** `MILE-213`, the build of `ADR-94`; an undeclared config behaves as before. | **substantive** |
> | 2026-11-07 | Bumped to `0.110`. Documents that a dependency caps the standing computed from `statuses.delivery.items` (a record whose items all resolve beside an unfinished dependency computes `partial_status`) and that `sequence.status-agreement` skips such a record with an info notice, so `partial_status` may stay a `progress` status. No new key; no `schema_version` bump. **Why:** the `ADR-96` amendment of 2026-11-07, accepted by the maintainer; a configuration without `items` or a sequencing pair is unchanged. | **substantive** |
> | 2026-11-07 | Bumped to `0.111`. Documents `extension_prefixes` on `header.field-set-consistency` (`MILE-141`): the per-type extension prefix, its fallback to `allow_extension_prefix` for a type it does not name, and its load errors (empty or whitespace prefix, a collision with a declared field, an undeclared type or one without `known_fields`). **Why:** `MILE-141` Done means item 3, built on the maintainer's decision of 2026-11-07. | **substantive** |
> | 2026-11-07 | Bumped to `0.112`. `relation_fields.title` names the field `urzua new` fills with the record's title, and `revision_log.version_bump.initial` the version it writes into the `version_bump` field; both are optional and leave the field blank when undeclared. A status listed in `sections.exempt_statuses` that no record of the type holds is reported by `type.dir-matches-nothing`. **Why:** `MILE-74` -- a scaffolded spec failed `check` on a blank `Version` and `Subject` that `new` could have filled; `MILE-7` -- an exemption that sets nothing aside was silent. | **substantive** |
> | 2026-11-07 | Bumped to `0.113`. Documents `statuses.delivery.items.kind`: a field and a vocabulary of kinds, each with optional `delivered_tiers` and `cited_records: success`, so a `decision` milestone is done when every item resolves at `Specified` or higher and cites only decided records; the load errors; opt-in. **Why:** the `ADR-96` amendment of 2026-11-07, accepted by the maintainer (`MILE-73`). | **substantive** |
> | 2026-11-07 | Bumped to `0.114`. Documents `embodiment.claim-expired` and `embodiment.claim-renewal-unattested` (`ADR-97`, `MILE-129`): the `periods`, `anchor_field`, `require_pin` and `max_batch` options, the most-specific-entry rule, the computed tier, the `spread_days` first-cycle offset, the load errors, and that declaring `claim_max_age_days` beside the rule is refused. Off until declared. **Why:** `MILE-129`, the build of `ADR-97`. | **substantive** |
> | 2026-11-07 | Bumped to `0.113`. Documents `embodiment.claim-expired` and `embodiment.claim-renewal-unattested` (`ADR-97`, `MILE-129`): the `periods`, `anchor_field`, `require_pin` and `max_batch` options, the most-specific-entry rule, the computed tier, the `spread_days` first-cycle offset, the load errors, and that declaring `claim_max_age_days` beside the rule is refused. Off until declared. **Why:** `MILE-129`, the build of `ADR-97`. | **substantive** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: rust/crates/urzua-core/src/config.rs@sha256:18818ee3b226, rust/crates/urzua-cli/tests/own_config_integration.rs@sha256:cba8b084a518, rust/crates/urzua-cli/tests/field_levels_integration.rs@sha256:3c8aa6715827 Reason: Pinned the files as they are now after checking each against the record it evidences: config.yaml and the own-config test still declare the adr, rfc, spec and condition types that SPEC-16, SPEC-17, SPEC-18 and SPEC-23 describe, with spec_shipped_integration.rs, rules/roadmap.rs, condition_type_integration.rs and work_types_integration.rs behind them, check.rs, rules.rs, check_integration.rs and fail_on_integration.rs still implement urzua check (SPEC-2), the workflows, the install-knope action and the release and gate test scripts still make up the pipeline SPEC-20 describes, the Makefile and checks.yml still dispatch the repository layout of SPEC-21, the harness modules, the bundled hook script and the harness integration tests still implement the request, verdict and adapter layout of SPEC-24, config.rs and the own-config and field-levels tests still implement SPEC-3, and acceptance.rs and acceptance_property.rs still implement SPEC-4. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Bumped to `0.115`. The pins on this spec's `Realized-by` locators were re-baselined against the files as they are after the sharded CI and the milestone `Kind` amendment landed on main (the `Re-baselined` row above); no behaviour this spec describes changes. **Why:** `MILE-129`, `ADR-97`: every stale pin is re-pinned with its real delta before expiry is enabled. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` cba8b084a518 -> 06fa48e432cb. Reason: Read the diff of each pinned file since the old pin and the claim still holds. own_config_integration.rs: one test added, own_config_declares_a_level_for_every_shipped_rule, which fails when a shipped rule has no declared level in the repository config; the existing tests are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.116`. The pins this spec's `Realized-by` holds on files changed in this change were re-baselined (the `Re-baselined` row above); no behaviour this spec describes changed. **Why:** a revision-log entry that adds a structural change needs a `Version` bump (`revision-log.version-bump-required`). | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` 06fa48e432cb -> 92a2b9ceca89. Reason: Read the diff of each pinned file since the old pin and the claim still holds. own_config_integration.rs: own_config_declares_a_level_for_every_shipped_rule now checks the parsed config's rule levels instead of text-matching the file; no other test changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.117`. Config load refuses a type whose `delivered_tiers` names a tier outside `items.resolving_tiers`, naming both. **Why:** round-4 review of the delivery items. | **substantive** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 18818ee3b226 -> df8b21e9c8a5. Reason: split parse_with_document_models, validate_relation_pairs, claim_expiry_problems and revision_log_problem in config.rs into named validation helpers (SPEC-22 100-line bound); behaviour unchanged, outputs byte-identical, validation order and messages pinned by the new validation_order_tests **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` df8b21e9c8a5 -> 20203e601224. Reason: Read the diff of each pinned file or range since the old pin against what this record evidences: config.rs gained the validate_ignore_markers helper, called first in validate_boundaries, which accepts ignore_marker on embodiment.back-pointer-resolution and embodiment.back-pointer-decision-accepted, validates the marker (non-blank, one line, no padding) ahead of the boundary-only checks so it covers every rule that takes the option (this replaces the boundary rule's inline check, with the same errors), refuses a marker inside the Implements: or Verifies: keyword on the two back-pointer rules and refuses two different markers on them; no other option, parse or default changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.119`. Documents `ignore_marker` on `embodiment.back-pointer-resolution` and `embodiment.back-pointer-decision-accepted`: the boundary rule's option reused as one marker for both rules and the evidence collector (differing values are a load error), excusing the whole line (not reported, not judged, not evidence), a load-time guard against a marker inside a back-pointer keyword, disclosure as `excused_lines` and an `info` notice in `check`, `fix` and `reverify`, and an unused marker reported once per line; opt-in. **Why:** `ADR-80` amendment of 2026-11-08, accepted by the maintainer. | **substantive** |
> | 2026-11-08 | Bumped to `0.120`. States that `urzua check` reports an unknown `harness` key, or an unknown key inside a guardrail, as a warning notice. **Why:** the `ADR-89` amendment of 2026-11-07 keeps these "reported, not an error", but only `harness install`, `doctor` and the session hook read them; a typo such as `enabeld` left the guardrail off while `check` was silent. | **substantive** |
> | 2026-11-08 | Bumped to `0.121`. Documents `statuses.delivery.items.pending`, an optional placeholder vocabulary for Done-means items in the shape of `statuses.pending`. **Why:** `ADR-96` amendment of 2026-11-08 (placeholder items). | **substantive** |
> | 2026-11-09 | Bumped to `0.122`. A back-pointer rule's `ignore_marker` is also refused at load when it has fewer than 3 non-whitespace characters, has no letter or digit, or is part of a declared record id head such as `ADR-`. **Why:** tightens the guard of the 2026-11-08 amendment, which refused only text inside a back-pointer keyword; `//`, `#` or `ADR-` loaded and excused every back-pointer line. | **substantive** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 20203e601224 -> 921027c81b7e. Reason: config.rs: read the diff since the previous pin; it adds generic_marker_problem and its call in validate_ignore_markers (a back-pointer ignore_marker shorter than 3 characters, with no letter or digit, or inside a record id head is refused at load) plus its test; this adds the guard this record now documents (0.122 row above), and no other claim changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.123`. A back-pointer rule's `ignore_marker` is also refused at load when, after removing the back-pointer keywords, the declared record id heads that start no record id, comment leaders and punctuation, it leaves fewer than 3 letters or digits (`// Implements:`, `# Verifies:`, `-- Implements: ADR`). **Why:** round-5 review: the guard refused only text inside a keyword or id head, so a padded marker such as `// Implements:` loaded and excused every back-pointer line. | **substantive** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 921027c81b7e -> 3cfc01bcd73e. Reason: Read the diff of config.rs since the old pin against what this record evidences: the only change is generic_marker_problem and its new helper strip_generic_head (a back-pointer ignore_marker that is only keywords, id heads, comment leaders and punctuation around fewer than 3 letters or digits is refused at load) plus its test cases; the behaviour this record evidences is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.124`. Note on the log: The version numbers of earlier `Bumped to` rows are not strictly increasing, and history is not rewritten: the order of the rows is the order the changes landed, and the current `Version` header is authoritative. Rows affected: `0.6` after `0.7`; `0.10` after `0.11`; `0.8`, `0.21` and `0.84` each twice; `0.113` twice, the second after `0.114` (the claim-expiry documentation row). **Why:** a review found the out-of-order and repeated numbers and a reader could be misled about which row introduced which version. | **structural** |
> | 2026-11-09 | Bumped to `0.125`. Documents `harness.outside_writes` (`allow`, `shared`, `deny`) and `harness.allow_paths`: an unknown value or a relative path is a load error, `allow_paths` beside a mode other than `deny` is reported by `doctor`. **Why:** `ADR-89` amendment of 2026-11-09 (outside writes), accepted by the maintainer: a linked worktree at a commit without gates was an unjudged place to write. | **substantive** |
> | 2026-11-09 | Bumped to `0.126`. Documents `drift` on `embodiment.claim-expired`: a per-evidence-category policy (`block`, `acknowledge`, `ignore`; undeclared is `block`) for what drift of a locator does to a renewal by `urzua reverify`, with its load errors. **Why:** `ADR-97` amendment of 2026-11-09 (drift policy); a drifted `spec:` locator is unpinned by design, so `reverify --pin-only` could not clear it and 66 of 355 claims could not be renewed. | **substantive** |
> | 2026-11-09 | Bumped to `0.127`. Documents `authority.decider_table` (`base`, `head`, `both`; undeclared is `head`): which revision's table `diff.decider-required` reads, the stricter of the head's and the base's declaration, a base with no config or no `authority` holding no deciders and no gates, an unreadable base falling back to the head table with a warning, an `info` notice with no `--base`; `urzua init` proposes `base` and `urzua doctor` warns when gates are declared without it. **Why:** `ADR-89` amendment of 2026-11-09 (decider table), accepted by the maintainer. | **substantive** |
> | 2026-11-09 | Bumped to `0.128`. `authority.decider_table`: a base with no config or no `authority` is not read as no gates (the head table is judged, with an `info` notice), and the base's `diff.decider-required` setting and `fail_on` apply when stricter. **Why:** `ADR-89` amendment of 2026-11-09 (decider table), after review found two ways to pass unjudged. | **substantive** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` a9ed37935648 -> dfce2332b3ce. Reason: Read the diff of each pinned file since the old pin and the claim still holds. config.rs: read the diff since the old pin; the only change is two derive lists (RuleLevel and FailOn gain PartialOrd and Ord, so the decider gate can take the stricter of two settings). No parsing, validation or field this record relies on changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.129`. `authority.decider_table`: notes that on a stale base with no `authority` the head table is judged and a pull request naming its own author passes; an up-to-date branch requirement or merge queue removes the route. **Why:** `ADR-89` accepted risk 13, documented by the orchestrator, pending maintainer review. | **structural** |
> | 2026-11-09 | Bumped to `0.130`. Marks the stale-base sentence of `authority.decider_table` as accepted by the maintainer on 2026-11-09; states that under `outside_writes: deny` a nested plain repository or submodule is outside the session repository and under `shared` stays unjudged like a separate clone; a back-pointer rule's `ignore_marker` has its keywords and id heads removed whatever their case before the specificity check. **Why:** maintainer decision of 2026-11-09 on `ADR-89` accepted risk 13; the review of the outside-writes amendment; `implements:` and `adr` were accepted as specific markers though they sit on every back-pointer line. | **substantive** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` dfce2332b3ce -> c1fbbe868c77. Reason: Read the diff of config.rs since the old pin and the claim still holds. The only change is in generic_marker_problem and validate_ignore_markers: a back-pointer ignore_marker has the back-pointer keywords and record id heads removed, and the keyword and id head containment checks made, case-insensitively, so implements:, IMPLEMENTS: ADR and adr alone are refused at load; plus new unit-test cases for those markers and for ADR-1 style markers that still load. Nothing this record evidences changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.131`. Re-pin rows in this revision log were reworded to name who re-verified, matching the tool's wording since 2026-11-09; hashes, reasons and dates are unchanged. **Why:** Maintainer decision, 2026-11-09. | **structural** |
> | 2026-11-09 | Bumped to `0.132`. A back-pointer rule's `ignore_marker` is also refused when it is a fragment of a keyword run into an id head (`ements: ADR-`) or is itself a record id (`ADR-1`); `drift` keys that differ only by whitespace are refused at load. **Why:** both markers loaded and excused every back-pointer line of a type or every citation of an id and the ids it begins, and two keys collapsed silently into one policy. | **substantive** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` c1fbbe868c77 -> d62499673ea9. Reason: config.rs: ignore_marker now refuses record-id markers (ADR-1) and keyword-fragment markers (ements: ADR-); drift keys differing only by whitespace are refused; nocite-style specific markers still load (test added); **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.133`. The record file extension `.md` is matched in any case (`X.MD` is a record), so a case-insensitive filesystem cannot hide a record from discovery or the acceptance gate. **Why:** the sixth review of the harness. | **substantive** |
> | 2026-11-09 | Bumped to `0.134`. Documents `authority.waivable` (`never`, `base`, `any`; undeclared is `any`): whether a waiver may silence `diff.decider-required`, the stricter of the base's and the head's applying; `init` proposes `never`; states that the configuration is protected only when a gate lists it. **Why:** `ADR-89` amendment of 2026-11-09 (gate waivers). | **substantive** |
> | 2026-11-09 | Bumped to `0.135`. `embodiment.claim-renewal-unattested` is described with the row-shape and drift-acknowledgement checks. **Why:** `ADR-97` item 6: a hand-typed row must not clear drift nobody read. | **substantive** |
> | 2026-11-09 | Bumped to `0.136`. A back-pointer rule's `ignore_marker` is also refused when it is the tail of a declared id head followed by digits (`DR-1`, `R-12`, `dr-2`). **Why:** such a marker is a substring of every citation of `ADR-1` and of the ids it begins, and loaded. | **substantive** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` d62499673ea9 -> 6daa34e96997. Reason: Read the diff of each pinned file since the previous pin. rust/crates/urzua-core/src/config.rs: generic_marker_problem also refuses an ignore_marker that is the tail of a declared id head followed by digits (DR-1, R-12), with test cases; nothing else changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.137`. The merge-base copy of a renamed record is matched by `Stable-Id` and the same record id, so a renumber reads as new. **Why:** `ADR-89` amendment (rename pairing). | **substantive** |
> | 2026-11-13 | Bumped to `0.138`. A type may declare `statuses: {pending: [...]}` without `values`; a declaration of neither is refused at load, and a type declaring `values` loads as before. The readers of `values` handle the empty list: `status.undeclared-value` and `authority.gates` say the type declares no values, and `urzua new` leaves the status blank. **Why:** `MILE-205` items 1-3, so a waiver type can hold a pending `Reason` without inventing a status vocabulary (`ADR-91`). | **substantive** |
> | 2026-11-13 | Bumped to `0.139`. A type's `sections` may declare `unique_headings`, `no_skipped_levels` and `order: {from: template}`, read by the opt-in rules `section.duplicate`, `section.level-skipped` and `section.order`; `no_skipped_levels` needs a `depth` of at least 2, and a bad value is refused at load. A type that declares none loads and is checked as before. **Why:** `MILE-104`. | **substantive** |
> | 2026-11-13 | Bumped to `0.140`. A declared `sections.order` whose template is missing or holds no section is a `section.order` error on each record of the type (it was a warning notice), so it gates `fail_on: warning`; duplicate detection is documented as exact, trimmed, case-sensitive text, and order matching as ignoring `required` aliases. **Why:** a notice does not set the exit code, so a deleted template would have switched the rule off silently. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` 92a2b9ceca89 -> 5aafdaf17779. Reason: Read the diff of each pinned test file since the previous pin. The repo() fixture helper now also copies the repository's .urzua/templates into the fixture, because the own config declares sections.order from templates; no assertion or test body changed; the claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Bumped to `0.141`. Documents the opt-in `drift_baseline: {ref}` option of `embodiment.consistency`: its shape, what a pre-existing record is, the unresolvable-ref error, and that it holds no list. Maintainer decision, 2026-11-13: exercised by fixtures, not declared in the own config, since it would hold out nothing. **Why:** `MILE-49`, decided by the `ADR-91` amendment of 2026-11-13. | **substantive** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 6daa34e96997 -> 33f505e4cb50, `rust/crates/urzua-cli/tests/own_config_integration.rs` 5aafdaf17779 -> f91ef0b83e49. Reason: own_config_integration.rs: its fixture strips the `drift_baseline` line, and it gains the test that this repository's baseline ref resolves; other assertions unchanged. config.rs gained the `DriftBaseline` type, the `drift_baseline` option of `embodiment.consistency` with its validation (`check_rule_drift_baseline`) and a unit test; no existing parsing changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 33f505e4cb50 -> ad8c3554a542. Reason: config.rs: only the doc comment on the `drift_baseline` option was reworded (drift a record already had at the ref, with the same pin); no parsing or validation changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` f91ef0b83e49 -> 5ca7a48405d4. Reason: own_config_integration.rs gained the test that the own config's shape accepts a drift_baseline on embodiment.consistency without declaring one; other tests unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` 5ca7a48405d4 -> e60116ae0a70. Reason: own_config_integration.rs: rustfmt wrapped one assert in the test added by this change; formatting only, no behaviour change. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Bumped to `0.142`. Documents `code.dangling-bug-reference` and its `extensions` and `code_comment_prefixes` options: bare file extensions required beside `back_pointer_paths`, comment leaders declared per extension with the back-pointer rules' set as the default, an id inside a URL not read; a dot, a glob or a blank entry, or a malformed leader declaration, is refused at load; `external_ids` and `ignore_marker` are the options of `citation.resolution` and the boundary rule, the marker read by this rule alone. **Why:** `MILE-108`, `RFC-41`, `ADR-100` -- the opt-in rule that checks source comments cite records that exist. | **substantive** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` ad8c3554a542 -> d07f1b749110, `rust/crates/urzua-cli/tests/own_config_integration.rs` e60116ae0a70 -> d6dcb432d05a. Reason: Read the diff of each re-pinned file against main and the claim still holds. own_config_integration.rs: adds the test the_own_config_reports_a_dangling_citation_in_rust_and_scripts_and_nothing_else; no existing test changed; config.rs: RuleSetting gains the optional extensions field, RULE_OPTIONS gains the extensions entry, validate_extensions refuses an entry that is not a bare extension, the optional code_comment_prefixes field with validate_code_comment_prefixes and its applicability check, validate_ignore_markers applies the generic marker guard to code.dangling-bug-reference, and the external_ids doc comment names PREFIX-LOW..HIGH instead of a sample range; no existing option, parse or default changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/field_levels_integration.rs` 3c8aa6715827 -> 255395e7d2ca. Reason: without_the_option_every_finding_takes_the_rule_level now also asserts that both blank fields are reported, so an empty findings list no longer passes; unchanged behaviour **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.143`. The test files this spec's evidence pins were hardened (exact exit codes, isolated git, visible root skips); the pins are re-baselined in the row above and the specified behaviour is unchanged. **Why:** the review's test findings; a re-baseline row is structural, so the version moves with it. | **structural** |
> | 2026-11-14 | Bumped to `0.144`. `## Resolution` states that a leading byte order mark is skipped and that a key repeated under `rules:` or `record_types:` is a load error naming the key. `drift_baseline`'s `ref` is a tag or a commit sha; a branch, `HEAD` or any ref that is neither is refused when `check` runs, with the reason. **Why:** the first-run review, findings 6.3, 6.6 and 1.4: a duplicate rule key disabled a rule silently, a BOM made the config unreadable, and a baseline on a branch hid all merged drift; the ref rule is the `ADR-91` amendment of 2026-11-14, decided by the orchestrator, pending maintainer review. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` d07f1b749110 -> 9b216fd928bd. Reason: Read the diff of each pinned file against main and the claim still holds. config.rs: strip_bom, read_in_window skips a BOM, unique_map refuses a repeated key under rules and record_types, and new unit tests; no other parsing or validation changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.145`. Documents that `identity.record-symlink-escapes` is on for every configuration and that a configuration sets its level or turns it `off`. Declaring it `off` raises a warning notice on every `check`. **Why:** `ADR-89` amendment of 2026-11-14. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 9b216fd928bd -> 6e7b740a88d5, `rust/crates/urzua-cli/tests/own_config_integration.rs` d6dcb432d05a -> 09c2431a2693. Reason: Pinned file(s) changed by the symlinked-record refusal: config.rs: default-on rules are known to the config (a rule on by default needs no declaration; its level or `off` is configurable); own_config_integration.rs: a revision row appended by an earlier re-pin in this change. The record's claim is unaffected by these changes. (Re-applied after merging main.) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 6e7b740a88d5 -> 9b216fd928bd. Reason: Pinned file(s) changed by the symlinked-record refusal: config.rs: default-on rules are known to the config (a rule on by default needs no declaration; its level or `off` is configurable). The record's claim is unaffected by these changes. (Re-applied after the config change and merging main.) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-15 | Bumped to `0.146`. Documents `harness.limits`: eleven keys with their defaults, the editor hook timeout as a floor of 120 with a ceiling of 600 (a host that kills the hook first lets the call proceed), the ten input caps as security floors, and the ceilings of the two recursion depths (256 and 1024) and of the MCP request line (64 MiB), a value below a floor or an unknown key under `limits` as a load error, `urzua harness limits`, and the installed timeout as drift. Adds `## Format invariants and security floors`, which lists the post-command cache paths and `.urzua/harness.lock` as format invariants and the ten harness input caps as security floors, each with its reason. **Why:** `ADR-101` amendment of 2026-11-15 (configuration owns behaviour), accepted by the maintainer; tracked by `MILE-232`; the maintainer's instruction for this change: "the input caps ... are SECURITY FLOORS. Today's value is both the default and the minimum". | **substantive** |
> | 2026-11-14 | Bumped to `0.147`. Documents that `embodiment.pin-stale` is on by default (maintainer decision, 2026-11-14: on by default), that a last-audit date after today is reported and ignored, and that a heading inside an HTML comment is not a section. **Why:** external review items 1.2, 1.5 and 1.7. | **substantive** |
> | 2026-11-16 | Bumped to `0.148`. Documents `attestation.reason` (`min_words`, default 3; `min_chars`, default 12), the reason minimum of `fix --rebaseline --apply` and `reverify --apply`. **Why:** the ADR-101 amendment of 2026-11-15: configuration owns behaviour, and a fixed minimum in code was not configurable. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 9b216fd928bd -> 305844777dc8. Reason: Read the diff of each re-pinned file since its previous pin: config.rs adds attestation.reason (ReasonMinimum: min_words default 3, min_chars default 12, and its check) with a unit test. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.149`. Documents `harness.report_outside_writes` (default `false`): an allowed write outside the repository is silent unless it is `true`. The default is a new behaviour, decided by the maintainer on 2026-11-16 ("yes hook should be silent by default and n config"), and stated as an exception to `ADR-101`'s rule that a key's default is today's value; under `shared` it is a gated move or protected path in a linked worktree that is refused, and any other linked-worktree file, a record included, is allowed with a notice (`MILE-278`). | **substantive** |
> | 2026-11-14 | Bumped to `0.150`. Documents `unread_markers: report` on the two back-pointer rules: undeclared, a marker line naming an id the matcher cannot read is an `info` notice (count and at most 20 `file:line`); declared, a finding at the rule's level; `ignore_marker` excuses it either way. **Why:** the adopter switchover found markers silently read as no back-pointer (`ADR-101`); a finding by default would change existing configurations.  `citation.issue-exists`'s `issue_refs` takes an optional `workers` (default 4, 1 to 16). | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 9b216fd928bd -> 76578456015b. Reason: Read the diff of each re-pinned file against main. the UnreadMarkers enum, the unread_markers RuleSetting option, its field-name list entry and its load validation (validate_unread_markers) were added; nothing else changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 9b216fd928bd -> 76578456015b. Reason: Read the diff of each re-pinned file against main. config.rs: the `unread_markers` rule option was added (UnreadMarkers enum, its field-name list entry and the load check validate_unread_markers that refuses it on any rule but the two back-pointer rules); nothing else changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 76578456015b -> 26b96561f2fa. Reason: Read the diff of each re-pinned file against main. config.rs: the `unread_markers` rule option (UnreadMarkers, its field-name entry, validate_unread_markers) and `issue_refs.workers` (IssueRefs::workers, REFS_WORKERS_DEFAULT/MAX, a 1-to-16 check in issue_refs_problem); nothing else. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 305844777dc8 -> 7207b798837c. Reason: Read the diff of each re-pinned file against main. config.rs: the `unread_markers` rule option (UnreadMarkers, its field-name entry, validate_unread_markers) and `issue_refs.workers` (IssueRefs::workers, REFS_WORKERS_DEFAULT/MAX, a 1-to-16 check in issue_refs_problem); nothing else. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.155`. Added the `hooks` key: the urzua arguments the pre-commit and pre-push hooks run and `on_not_run`, defaulting to today's `check --base HEAD`, `check` and `block`. **Why:** `MILE-220` adds `urzua hooks install`, and `ADR-101` (amendment of 2026-11-15) puts values that shape behaviour in configuration. | **substantive** |
> | 2026-11-16 | Bumped to `0.151`. Adds `harness.guardrails.editor-hook.pending_pair` (`allow` or `refuse`, default `allow` by the maintainer's decision of 2026-11-16, an exception to the `ADR-101` amendment of 2026-11-15). **Why:** an agent could make a paired change to two records only through the shell (`MILE-287`). | **substantive** |
> | 2026-11-16 | Bumped to `0.151`. Documents the optional `revision_log.evidence_class`: the class of re-pin rows, defaulting to `tool_class`, a load error when not in `classes`; left out of `version_bump.classes`, a re-pin needs no bump. **Why:** maintainer decision of 2026-11-16 that a re-pin stops bumping a spec's version, recorded in the `ADR-67` amendment; built in `MILE-284`'s pull request. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 170c2efa746e -> a7b0b06e70f3. Reason: config.rs adds the optional revision_log.evidence_class key, RevisionLogShape.evidence_class defaulting to tool_class with for_evidence, and a load error when evidence_class is blank or not in classes; a config that declares none behaves as before. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 7207b798837c -> 0b3481a4fe1c. Reason: config.rs adds the optional top-level `hooks` key (HooksDecl, HookOnNotRun) with its load-time validation and error variant; every existing key and default is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 7207b798837c -> 170c2efa746e. Reason: config.rs adds the optional revision_log.evidence_class key and RevisionLogShape.evidence_class (defaulting to tool_class) with for_evidence; a config that declares none behaves as before. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.153`. Adds `## Rule vocabulary`: `implements_marker`, `verifies_marker`, `comment_leaders`, `trailing_comment_leaders`, `closing_verbs`, a `y-statement` shape's `phrases`, `statuses.placeholders`, `rejected_values` (on `override.unreviewed` and on the suppression type) and `waiver_fields`, each defaulting to the list compiled in before it; a declared list replaces the default except for the two `rejected_values`, which add to a floor; an empty list is a load error. Adds the pin marker, the scaffold placeholder, the override log columns, the managed-block markers and the waiver fields the matching grammar reads to the format invariants, and the reviewer and suppression rejection words to the security floors, each with its reason. **Why:** `ADR-101` amendment of 2026-11-15, accepted by the maintainer; tracked by `MILE-233`. The replace-or-add semantics and the empty-list refusal were decided by the builder on 2026-11-16, pending maintainer review. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` a7b0b06e70f3 -> ec1fb66a9d97. Reason: config.rs adds the vocabulary options (implements_marker, verifies_marker, comment_leaders, trailing_comment_leaders, closing_verbs, rejected_values, waiver_fields) with their load checks, a refusal of a null type rejected_values and of a colon-only marker. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` ec1fb66a9d97 -> af22a41210be. Reason: config.rs: RecordTypeConfig gains header_out_of_scope, choosing the quiet no-header cause only for a headerless type that declares no field; loading unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.154`. Evidence pins re-baselined for `MILE-265` (the `Re-baselined` row above: `config.rs` gains `RecordTypeConfig::header_out_of_scope`); the specification text is unchanged. **Why:** a re-pinned versioned spec carries a version bump. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` 0b3481a4fe1c and a7b0b06e70f3 -> d893e7e95cb8; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **structural** |
> | 2026-11-16 | `hooks` revised before merge: `on_not_run` defaults to `warn` and is read when the hook runs, and each hook may run only `check` or `audit`; the measured cost of the pre-commit check is stated. **Why:** review of `MILE-220`'s pull request: a blocking default stops contributors who never installed urzua, and any other subcommand could write, reach the network or recurse. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` d893e7e95cb8 -> 8a96d6d3905f. Reason: config.rs: the hooks key's on_not_run now defaults to warn and validate_hooks allows only check or audit as the hook command; every other key and default is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | `hooks` may not pass `--config`, `--stdin-path` or `--actors`, and the flags that narrow a hook's check are named as able to weaken it. **Why:** a re-check of `MILE-220`'s pull request: a flag naming another file could print it on every commit. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 8a96d6d3905f -> 4285ca9e4458. Reason: config.rs: validate_hooks also rejects --config, --stdin-path and --actors in a hook's check arguments; every other key and default is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 4285ca9e4458 -> e56be4912522. Reason: config.rs: validate_hooks also rejects --config, --stdin-path and --actors in a hook's check arguments; every other key and default is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | `hooks.<hook>` may be a map with `command` and `managed` (`block` or `declared`); a declared hook is the repository's assertion, checked by `urzua hooks verify --run`. **Why:** a third review of `MILE-220`'s pull request: reading a hook's text cannot prove a line runs, and the maintainer asked for configuration that supports hooks a repository maintains itself. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` e56be4912522 -> f74531f49e9c. Reason: config.rs: hooks.<hook> may be a map with command and managed (block or declared) as well as a list, and args() fills in each hook's default; every other key and default is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Adds `hooks.verify_timeout_seconds` (default 600). **Why:** a fourth review of `MILE-220`'s pull request: `urzua hooks verify --run` ran a hook with no time limit. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` f74531f49e9c -> 04472363242c. Reason: config.rs: the hooks key gains verify_timeout_seconds (default 600, at least 1), and hooks.<hook> may be a map with command and managed; every other key and default is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Bumped to `0.156`. Documents the optional `revision_log.narrative_column` (default `Change`): the narrative header cell of a log `fix` creates; it may stand alone. **Why:** `MILE-310` -- the created log's header comes from configuration, not an engine literal. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 04472363242c -> 9a0e556d7191. Reason: config.rs adds the optional revision_log.narrative_column key (default Change, not blank, may stand alone) to RevisionLogDecl and RevisionLogShape, leaving a config that omits it unchanged; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Bumped to `0.157`. A revision-log column-name key (`class_column`, `date_column`, `narrative_column`) holding `\|` or a line break is a load error. **Why:** review of `MILE-310`'s pull request -- such a name would break the header of a log `fix` creates. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 9a0e556d7191 -> 9b878358f929. Reason: config.rs rejects a pipe or line break in a revision-log column-name key and moves the per-key name checks into named_key_problem; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 9b878358f929 -> 92f35c74119a. Reason: config.rs moves the doc comment of revision_log_problem back above that function, with no change in behaviour; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Bumped to `0.158`. Adds `hooks.path`, the directory the hooks are committed in, which `urzua hooks install` points `core.hooksPath` at and the reports name while a clone is not pointed there, and `hooks.print_success` (default false), which restores the line `urzua hooks run` printed on a clean run. **Why:** `MILE-309`: a fresh clone of a repository with committed hooks was told to write a hook under the git directory; `MILE-312`: a clean hook run printed a line on every commit. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 04472363242c -> 98204e0e0814. Reason: config.rs: the hooks key gains path (a relative directory inside the repository, validated) and print_success (default false); every other key and default is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 98204e0e0814 -> 1110a9945a86. Reason: config.rs: hooks.path also rejects '.', '..', empty parts and a first component of .git; hooks.print_success is unchanged; every other key and default is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 1110a9945a86 -> cc9ac43c376f. Reason: config.rs: hooks.path validation moves into hooks_path_problem, which also rejects a leading '~', a backslash, colon or control character in any part, and .git in any part compared case-insensitively; every other key and default is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` cc9ac43c376f -> 5b7ad3cd442c. Reason: config.rs: hooks.path also rejects names Windows or HFS+ read as .git (trailing dots or spaces, GIT~1, ignorable zero-width characters); every other key and default is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 92f35c74119a -> 10513fd0fc15. Reason: merged main: the pin held main's config.rs; the merged file adds this branch's hooks.path and hooks.print_success keys and their validation to main's revision-log column validation, both unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Adds target types for reference fields: a `pointer_fields` entry may be `{name, targets}`, and a relation pair may declare `target_types`; both are judged by `pointer.target-type`, and `urzua graph` lists relation-pair edges. **Why:** `MILE-259`: a link to a record of the wrong type could not be expressed as a finding. | **substantive** |
> | 2026-11-16 | Bumped to `0.156`. Adds `harness.guardrails.post-command.base` (default `origin/HEAD`) and `base_match` (default `info`): a gated change whose content is the base ref's is reported in one sentence at that level, still printed, advisory because the refs are local. **Why:** the maintainer reported on 2026-11-16 that the report after a pull of the default branch could not be understood. | **substantive** |
> | 2026-11-16 | `post-command.base` lowers a report only when it is a remote-tracking ref; matching compares raw bytes; a change of `base` or `base_match` is reported at `error` and lowers nothing for that command. **Why:** `MILE-311`, decided by the orchestrator on 2026-11-16, pending maintainer review, after a security review of its pull request showed a clean filter could forge a match and a command could lower its own report through the comparison rule. | **substantive** |
> | 2026-11-16 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.158 by this merge, the next number above the higher side's 0.157, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.156 and 0.157, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-11-16 | Bumped to `0.156`. Adds the per-type `field_values` vocabulary and its rule `field.value-not-declared`, on by default at `error` wherever a type declares one; adds `when_field` to `statuses.require` and `statuses.forbid` entries, combined with `when` by AND, with load errors for a condition on an undeclared field, the status field or a value outside the field's vocabulary; the required-and-forbidden refusal now covers entries a record could meet together. The `field_values` and `when_field` shapes, exact matching, element-wise checking of a list value and the rule being on only where a vocabulary is declared were decided by the builder on 2026-11-16, pending maintainer review. **Why:** `MILE-248` (enumerated values only) and `MILE-319`: a field was a name plus presence, and a requirement could depend on the status alone. | **substantive** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 92f35c74119a -> 052ffdb64844. Reason: Merged main into the MILE-259 target-type branch. config.rs: a pointer_fields entry may be {name, targets}, Config gains a skipped pointer_targets map, RelationPair gains optional target_types, new load error InvalidPointerTargets; every other key unchanged. rules: new rule pointer.target-type (catalog.rs, pointer.rs, table.rs; default-on at error, not-enabled when nothing is declared); relation.rs cross-type-disallowed defers to it. graph.rs lists relation-pair edges. fix.rs, migrate.rs, property.rs, type_scope.rs, sequence.rs: fixtures add the new fields; fix.rs also carries main's change that a re-pin creates a missing revision log. check_integration.rs: the header-none fixture declares a target list. SPEC-3 documents the keys. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 052ffdb64844 and 10513fd0fc15 -> b6ac9d56ae0f; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.159 by this merge, the next number above the higher side's 0.158, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.158, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-17 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.159 by this merge, the next number above the higher side's 0.158, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.158, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-11-17 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.160 by this merge, the next number above the higher side's 0.159, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.159, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-11-17 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.159 by this merge, the next number above the higher side's 0.158, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.156 and 0.158, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 10513fd0fc15 -> a0d942d7e73e. Reason: config.rs: RecordTypeConfig gains the optional field_values map, validated at load by field_values::validate; every other key and default is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) a0d942d7e73e and b6ac9d56ae0f -> 8827e0da41fb; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.160 by this merge, the next number above the higher side's 0.159, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.159, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-17 | At `0.160` after merging main's target types and hook path text: a finding of a `when_field` entry names the status only when the entry declares `when`, and names every conditioned field; a status-only required-and-forbidden conflict keeps its earlier wording; `field_values` and `when_field` read non-string scalars as text and refuse a null entry or a key with no value, naming the key; the example is a complete type and the require/forbid rules are stated to need enabling. **Why:** review of the pull request for `MILE-248` and `MILE-319`. | **substantive** |
> | 2026-11-17 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.161 by this merge, the next number above the higher side's 0.160, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.160, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 8827e0da41fb -> 4c2fb7f2d848. Reason: config.rs: merged main's pointer target types, hooks.path and post-command base keys; this branch adds the optional field_values map with a deserializer that reads scalars as text and refuses null, validated at load **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Bumped to `0.162`. A type declaring `statuses.delivery.items` need not list the evidence field in `required_fields` or `known_fields` (it is still required of a `delivery` without `items`); the rules that judge a checklist and the two status-requirement rules are on by declaration, and only an `off` entry for `status.delivery-agreement` is refused at load; an incomplete checklist declaration is refused naming the missing key and printing the smallest block that loads; the embodiment `evidence` categories gain `record`, which counts only where a tier declares it, and a `record:` locator in a Done-means item must name a record of a declared type (decided by the builder, accepted by the maintainer on 2026-11-17: "I'm happy with the decisions the builder made."); a `record:` locator in a `Realized-by` header must name one too, which extends that to the header (decided by the builder on 2026-11-17, pending maintainer review). **Why:** `MILE-335`, `MILE-326` and an adopting repository's report on setting up a checklist; a configuration that declares none of these keys is unchanged. | **substantive** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 4c2fb7f2d848 -> e2981c06fd24. Reason: rust/crates/urzua-core/src/config.rs: Config gains a skipped declared_status_entries field, filled at load from the validated status declarations; no key is read or written differently **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Bumped to `0.163`. The decision that a `record:` locator in a `Realized-by` header must name a record of a declared type is marked accepted by the maintainer, with the words given; no behaviour changes. **Why:** the maintainer accepted it on 2026-11-17 after it had been recorded as pending review. | **structural** |
> | 2026-11-17 | Bumped to `0.164`. Adds `harness.guardrails.acceptance.in_session` (`refuse`, the default, or `ask`) and `acceptance.approval_minutes` (1 to 1440, default 60): with `ask` an agent's gated move is put to the person through the agent host with its receipt, and a confirmed approval lets the local commit check accept the move with no actors file; CI is unchanged. A configuration that does not declare the key behaves as before (`ADR-101`). The key's name, its values, `approval_minutes` and the permission modes the Claude Code adapter asks in were decided by the builder on 2026-11-17, pending maintainer review. **Why:** `ADR-102`, as amended on 2026-11-17 with the maintainer's acceptance ("I'm happy for you to amend ADR 102. I'll give you my acceptance."): the host asks the person about the edit; an adopting repository reported that its maintainer's approval in chat was refused at the edit and at commit. | **substantive** |
> | 2026-11-17 | Bumped to `0.165`. `acceptance.in_session: ask` needs the `post-command` guardrail; with it, an uncommitted gated move without a confirmed, unused approval is an error at the local check whatever `require_evidence` says; the receipt is a local record. Decided by the builder on 2026-11-17, pending maintainer review. **Why:** a security review of the pull request that builds it found that never asking was rewarded and that a shell can forge an approval. | **substantive** |
> | 2026-11-17 | Bumped to `0.166`. With `in_session: ask` a gated move with no approval is judged as without the mode (`require_evidence` decides); only a pending or invalid approval is an error, and a confirmed one satisfies the check. **Why:** the orchestrator withdrew the instruction that made a move with no approval an error, because it blocked a maintainer committing an acceptance he made himself. | **substantive** |
> | 2026-11-17 | Bumped to `0.167`. `acceptance.in_session: ask` stores nothing: `approval_minutes` and the requirement of `post-command` are removed, and under `require_evidence` a record's receipt row lowers the local finding to info as unverified. **Why:** Removing the stored approval, with the shape stated here (nothing stored; no second hook, no approvals folder, no forgery report; approving writes the file with a revision-log note worded as recorded and not verified; declining writes nothing and leaves nothing behind; hand edits and the commit check as before, except that under a local `require_evidence` the note is honoured at commit as unverified), was accepted by the maintainer on 2026-11-17: "I accept." | **substantive** |
> | 2026-11-18 | Bumped to `0.168`. States the definition of a receipt row the local check honours under `require_evidence` (a row the diff adds to the declared revision log, naming the record's id and the statuses left and entered, dated the day of its change); the mode asks only for one gate, an existing record and the path as written. **Why:** a security review of the pull request that builds it found the earlier match accepted rows outside the log, misdated or from an earlier move; decided by the builder and the orchestrator on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-18 | Closing note on this pull request's earlier rows: the rows of 2026-11-17 for `0.164`, `0.165` and `0.166` describe intermediate states the merged change does not contain (`acceptance.approval_minutes`, the requirement of `post-command`, and stored approvals that were pending, confirmed or invalid); `0.167` and `0.168` describe what ships. **Why:** rows are history and stay; this says which of them never shipped. | **structural** |
> | 2026-11-18 | Bumped to `0.164`. A `pointer_fields` entry may add `part_of: true` to declare containment (it requires `targets`; one per type); `roadmap.group_by` follows a record to its nearest ancestor's value when the record carries none; a new optional `export.link_prefix` makes each exported record carry a `link`. **Why:** `MILE-330` and its amendment of 2026-11-18, and `MILE-344`: a reference with a target type does not say "is part of", and the roadmap's grouping returned `null` under a child whose group field lives on its parent. Decided by the builder on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` e2981c06fd24 -> 63cc3a95e1a4. Reason: config.rs: Config gains a skipped part_of map and an export declaration (ExportDecl with link_prefix, validated at load, new InvalidExport error); every other key and how it is read is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.169 by this merge, the next number above the higher side's 0.168, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.164 and 0.168, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-11-18 | Bumped to `0.170`. A `part_of` field names one record (several give no parent and `parent_ambiguous`); `export.link_prefix` is restricted to `https://` or `http://` and a host, or a path starting with a single `/`, in URL-safe characters, and the exported link percent-encodes the path. **Why:** the review of the board's pull request: a prefix such as `https://h.test/"><script>` or `//evil.example/` was accepted, and a record with two containers listed itself under one of them only. Decided by the builder on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 63cc3a95e1a4 -> b3c446ff6ddd. Reason: config.rs: export.link_prefix is validated as https:// or http:// and a host, or a path with a single leading /, in URL-safe characters, and link_for percent-encodes the path; nothing else changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` 09c2431a2693 -> 69a7014fd422. Reason: the test exempts rules in NOT_YET_RELEASED (status.children-agreement) from needing a declared level in this repository's config until a release carries the rule, and fails when an exempt rule is declared. The claim this record makes about that code still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-19 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` b3c446ff6ddd -> 445d214b3aa2. Reason: config.rs adds the types rule option, its load errors (unknown type, empty list, refused rule), Config::rule_judges_type and their unit tests **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-20 | Bumped to `0.171`. `acceptance.in_session: ask` also approves a gated move by the person's answer to urzua's question where the host shows no prompt; no new key or value. **Why:** `ADR-105` (Proposed): the maintainer said on 2026-11-20 "we should support both ... the current way is not working for any of the repos I work on" and chose "Trust them (Recommended)" for whom the route trusts. | **substantive** |
> | 2026-11-20 | Bumped to `0.172`. Documents `section.decided-body-changed` and its options `decision_types` and `appendable_sections`: the status is read at the merge base, text is compared as words, and enabling it without `decision_types` or with an `appendable_sections` entry that does not compile is a load error. **Why:** `MILE-350`, `MILE-88`. | **substantive** |
> | 2026-11-20 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 445d214b3aa2 -> 1a59ba010924, `rust/crates/urzua-cli/tests/own_config_integration.rs` 69a7014fd422 -> 26eec9c1f475. Reason: section.decided-body-changed was added: a RULE_ constant in catalog.rs, a RuleDef entry in table.rs, a module line in rules.rs, DecidedBodyOpts in options.rs, two RuleSetting options and a load check in config.rs, the merge base's copy read for the new rule in check.rs, one id in NOT_YET_RELEASED and a header-none test arm in the integration tests, and SPEC-3 and SPEC-2 prose and rows. Existing rules and every claim each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-20 | Bumped to `0.173`. The three choices of `section.decided-body-changed` (status read at the merge base, a section added at any section boundary, the option names `decision_types` and `appendable_sections`) are recorded as approved, replacing "decided by the builder, pending maintainer review". **Why:** the maintainer, said in the orchestrating agent session on 2026-11-20: "happy with builer choice". | **substantive** |
> | 2026-11-20 | Bumped to `0.174`. `section.decided-body-changed` drops `exempt_sections` (no case for it) and compares a renamed record with its copy under the old name; the example uses the pattern `^Amendment \(\d{4}-\d{2}-\d{2}[,)]`, a matching section may be added at any section boundary, a pattern is case-sensitive and unanchored unless it starts with `^`, and leading `>` marks are ignored. **Why:** review of pull request #616: a renamed decided record skipped the rule, and `exempt_sections` skipped the added-section check for sections before an exempt one. | **substantive** |
> | 2026-11-20 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 1a59ba010924 -> d6cf0c6d8e55. Reason: review fixes for section.decided-body-changed: exempt_sections is removed from config.rs, options.rs and table.rs, a record renamed in the diff is read against its old copy (check.rs, table.rs), the rule table and SPEC-2 and SPEC-3 say so, and tests are added; the claims this record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-20 | Bumped to `0.175`. The approval of the `section.decided-body-changed` choices is cited as said in the orchestrating agent session on 2026-11-20, not on pull request #616. **Why:** the rows of `0.173` and the paragraph under "Decided records keep their body" named the wrong place; review of pull request #616. | **substantive** |
> | 2026-11-20 | Bumped to `0.176`. `section.decided-body-changed` reads the merge base's copy with the type's declared header, including `fields: {from: prefix-lines}`. **Why:** review of pull request #616: a record of a prefix-lines type had an unreadable base header, so its rewrite was not examined. | **substantive** |
> | 2026-11-20 | Bumped to `0.177`. `section.decided-body-changed` compares the lines above a header, such as the title before prefix-lines fields, and states where an amendment goes when the revision log has no heading of its own. **Why:** review of pull request #616: a changed title above a prefix-lines header was not compared. | **substantive** |
> | 2026-11-20 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` 26eec9c1f475 -> 69a7014fd422. Reason: own_config_integration.rs: section.decided-body-changed is removed from NOT_YET_RELEASED now that release 0.4.13 carries it and the configuration declares it; the test logic is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-21 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` 69a7014fd422 -> 042aba542b24. Reason: own_config_integration.rs changed only by emptying NOT_YET_RELEASED now that status.children-agreement is declared in the configuration; the tests those specs pin it for are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-22 | Bumped to `0.178`. A resolver's member entry may declare a `kind`, validated at load (charset, unique within the resolver), and a symbol scope may end in `[kind]` to try only the entries of that kind; an undeclared kind is reported, an unsuffixed scope resolves as before. Grammar, resolution, reasons and vectors 25-29 added. **Why:** `MILE-352` / `ADR-74` amendment of 2026-11-22: a field and a method of one name (`Population::unreadable`) could only be pinned by line range. The maintainer chose this spelling (2026-11-22, AskUserQuestion answer to the orchestrating agent): question "MILE-352: ... How should a locator tell them apart? Any grammar change is an ADR-74 amendment you'd accept.", answer "Declared kind suffix (Recommended)". | **substantive** |
> | 2026-11-29 | Bumped to `0.179`. Documented `evidence.accepted-uncited` and its options `types`, `statuses` (omitted: each type's declared `success`) and `tiers` (required). **Why:** `MILE-378` -- an accepted record that no test cites was reported by nothing. | **substantive** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` d6cf0c6d8e55 -> f38ba80819e3. Reason: Read the diff of each pinned file; MILE-378 adds evidenced_by and the evidence.accepted-uncited rule, and no existing behaviour changes. rules.rs: declares the evidence module and the rule id constant. rules/table.rs: one RuleDef entry for the rule (options statuses, tiers; population record). rules/catalog.rs: the rule id in the catalog list. rules/back_pointer.rs: the evidence collector also records each Verifies: citation's file and line in a new test_citations map; the existing code and test sets are unchanged. config.rs: the statuses and tiers rule options and their option-table entries. report.rs: an optional evidenced_by on the explain report and an evidenced_by list on each exported record. commands/explain.rs: a record id resolves to its record's path (a path that exists wins) and a record path gains evidenced_by. commands/export.rs: each exported record carries evidenced_by, with a notice if the Verifies: comments cannot be read. commands/check.rs: the back-pointer sources are read when this rule is the only one selected. tests/check_integration.rs: the every-rule fixture declares tiers for the new rule. SPEC-3: a new section documents the rule's options. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` 042aba542b24 -> cd24797adbd9. Reason: Read the diff: suggested_action_integration.rs counts 82 shipped rules (evidence.accepted-uncited added); own_config_integration.rs lists evidence.accepted-uncited in NOT_YET_RELEASED, because the pinned release rejects a rule key it does not know. No other assertion changes **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Bumped to `0.180`. Documented the per-type `recursive` declaration: a type's directories hold records in nested folders too, one identity namespace across them, and a recursive directory containing another declared directory is a load error. **Why:** `MILE-254`; `RFC-35` proposed `recursive: true` and deferred it until a corpus asked, and `RFC-52` (skill linting) needs nested layouts. | **substantive** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` f38ba80819e3 -> 28a0b9aa93db. Reason: Read the diff of each pinned file. config.rs: RecordTypeConfig gains `recursive` (serde default false); owns_dir also matches folders beneath a recursive directory; validate_recursive_dirs (run last in validate_record_types) refuses a recursive directory containing another declared directory with the new NestedDir error; test fixtures set recursive: false. A type without `recursive` behaves as before. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Bumped to `0.181`. Adds the per-type `field_formats` key (`pattern`, `forbid_pattern`, `max_length` per declared field) and its rule `field.value-format`, on by default at `error` wherever a type declares one, with load errors for an invalid pattern and a field the type does not declare. The separate key (not a mapping inside `field_values`), unanchored patterns, a length in characters and the refusal of the status, pointer and narrative fields were decided by the builder on 2026-12-07, pending maintainer review. **Why:** `MILE-381`: a field whose values are open but shaped could not be judged, and `RFC-52`'s skill records need a name pattern and length limits. | **substantive** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 28a0b9aa93db -> b1bf087f4c94. Reason: config.rs: RecordTypeConfig gains the optional `field_formats` key and the load calls field_formats::validate (MILE-381); a test literal gains `field_formats: None`; existing keys unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Bumped to `0.182`. `urzua new` reports a missing `extra_dirs` entry in its `notices` only, not on stderr. **Why:** `MILE-366`: a command printing a report writes nothing on stderr. | **substantive** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` cd24797adbd9 -> f7be8de7725f. Reason: Read the diff of own_config_integration.rs: NOT_YET_RELEASED is emptied because the config declares evidence.accepted-uncited, and one test is added for that declaration (MILE-378); no existing assertion changes **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Bumped to `0.183`. A tier of the `embodiment` declaration may name an evidence category beyond `test`, `code`, `spec` and `record` (`evidence: result`), which every record type may then cite in `Realized-by` and Done-means items, pinned like any locator and never run; a locator whose prefix no built-in or declared category names is `embodiment.locator-exists`' `locator-category-unknown`. A configuration that declares no further category reads as before. **Why:** `MILE-405`, `ADR-111` item 3; decision 1206 (org status page, 2026-12-07): "C: make evidence categories declarable under embodiment.tiers now, so any type can declare a result category". | **substantive** |
> | 2026-12-09 | Bumped to `0.184`. Adds the per-type `schedule` key (`target`, `estimate`, `priority`, `priority_order`, each naming a declared field) and its rule `schedule.past-target`, on by default at `info` wherever a type declares `schedule.target`, with load errors for an undeclared, status, pointer or narrative field, a repeated field, a `priority_order` without `priority`, and a `target` on a type with no finishing status. **Why:** `MILE-410` (first part, this pull request): `urzua roadmap` could not order work by a priority or a date a repository declares, and nothing reported a target that had passed. | **substantive** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` b1bf087f4c94 -> d959c29008d6. Reason: config.rs: RecordTypeConfig gains the optional `schedule` key and the load calls schedule::validate (MILE-410); no existing key changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Bumped to `0.184`. `identity: {from: name}` takes a record's id from its file name, with no number, in `ADR-112`'s grammar; one name across `dir` and `extra_dirs` is an `identity.collision`; `field` names a header field that must equal the id, reported by `filename.title-consistency`; a name id is a reference only where a type declares name ids; `check` reports `examined.name_ids`. A configuration that declares no name ids reads as before. **Why:** `MILE-380`'s name-id items for the file layout, built to `ADR-112`. | **substantive** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` b1bf087f4c94 -> 353d85d30380. Reason: Read the diff of each pinned file. config.rs: RecordTypeConfig gains declares_name_ids and id_prefix and Config gains name_id_prefixes, read-only helpers; no parsing or validation changes **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 353d85d30380 and d959c29008d6 -> 36251c4ce480; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.185 by this merge, the next number above the higher side's 0.184, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.184, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-09 | Bumped to `0.185`. `layout: folder` with `entry` makes each record a folder read from its entry file, every other file an attachment; its id is read from the folder name, numbered or under `identity: {from: name}`; `folder.entry-missing`, `folder.attachment-missing` and `folder.attachment-unreferenced`, on by default once a type declares the layout; `examined.attachments`; `urzua new` writes `<dir>/<name>/<entry>`; `citation.path-exists` accepts a path relative to the folder. A configuration that declares no folder layout reads as before. **Why:** `MILE-380`'s folder-layout and attachment items, built to `ADR-111` point 1 and `ADR-112` point 1. | **substantive** |
> | 2026-12-09 | Bumped to `0.186`. `folder.entry-missing` also reports a path directly in a `layout: folder` directory, outside every record folder (a stray entry file, a symlinked folder), unless `exclude_files` names it; `folder.attachment-missing` reads reference definitions and percent-decodes a destination with its parentheses balanced; `check --stdin-path` reports `not-run` for an attachment, so a full `check` finds a broken link added in one. **Why:** review of #769: each was skipped in silence or misread. | **substantive** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 353d85d30380 -> 36934c3fc2ae. Reason: config.rs: RecordTypeConfig gains layout and entry with validation, and path predicates (governs_path, holds_path, walks_beneath) for folder records **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 36934c3fc2ae -> 39e3265819a9. Reason: config.rs: ConfigError::NestedDir carries one by_folder flag in place of two strings, keeping the error small; message text unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 36251c4ce480 and 39e3265819a9 -> d21359e50de4; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.187 by this merge, the next number above the higher side's 0.186, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.186 and 0.185, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-09 | Bumped to `0.188`. `claim.status-agreement` gains the optional `trailers` option: commit-message trailer keys a repository declares as a claim source, read over the `--base` range, judged and worded as a closing-verb claim; none declared reads no commit message. **Why:** milestone 412 (commit trailers as a claim source), named without its id because the record is not on main yet. | **substantive** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` d21359e50de4 -> 71e5a1102096. Reason: config.rs: RuleSetting gains the trailers list option, validated with the closing_verbs vocabulary checks plus a trailer-key character check **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Bumped to `0.189`. The `trailers` text and its earlier revision row name the milestone that adds the option without its id, because that record is not on main yet; nothing else changes. | **structural** |
> | 2026-12-09 | Bumped to `0.190`. Documents `harness.guardrails.protected-paths.refuse_at_edit`: the protected paths an agent's edit is refused at, every other one reported after the edit; undeclared, every protected path is refused as before. `hooks.on_not_run: warn` prints the `not-run` report instead of a line of prose. **Why:** `ADR-114` items 1 and 3 and their amendments of `ADR-107` and `ADR-89` section 4, built by `MILE-417`. | **substantive** |
> | 2026-12-10 | Bumped to `0.191`. Adds `whole_value` to a `field_formats` entry: `true` judges the field's value as one string instead of per comma-separated element, default false. **Why:** `MILE-401`: a limit or pattern on prose that holds a comma was applied to each part. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 71e5a1102096 -> 918d45fd8d06. Reason: config.rs gained the unknown-key sentence and its unit tests; explain_types_integration.rs accepted_keys now stops its key list at the line marker; harness_integration.rs gained one test; a spec or milestone gained only a re-pin row; nothing the records cite changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.192`. `diff.decider-required`'s `require_evidence` takes `expected` as well as `true` and `false`: an error with no actors file only on a run marked `--actors-expected`. **Why:** `MILE-375`. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 918d45fd8d06 -> 503724c87d6a. Reason: MILE-375 only, config.rs differs from main's pinned copy in two ways: it adds the RequireEvidence enum (Never, Expected, Always; its required(actors_expected) method; a serde form that reads and writes true, false or 'expected'), and RuleSetting.require_evidence is Option<RequireEvidence> instead of Option<bool>, its doc comment naming 'expected'. MILE-346's newer_urzua_hint and the changed ConfigError::Parse message are already on main and accounted for by its own re-pin row **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.193`. The `in_session: ask` receipt-row paragraph says the row is read where `require_evidence` requires evidence on the run: `true`, or `expected` on a run marked `--actors-expected`. **Why:** review of `MILE-375`'s pull request; the text named `require_evidence` only as on or off. | **substantive** |
> | 2026-12-10 | Bumped to `0.192`. A type's `statuses` declaration gains `paused`: the non-terminal statuses a person writes to park work, a subset of `values` disjoint from `success`, `failure`, `progress` and `blocked`, with each violation a load error naming the status. A paused record exports `state: paused` and is not ready, is left off the roadmap's ready list and the board's Ready column, and as a parent does not disagree with finished or started children. States that the export's `state` and `ready` do not read `statuses.blocked`. **Why:** `MILE-360`: with the parked status in `values` and no role, the export gave the record `not-started` and `ready: true`, and `blocked` does not fit work nothing blocks. | **substantive** |
> | 2026-12-11 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.194 by this merge, the next number above the higher side's 0.193, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.192 and 0.193, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-10 | Bumped to `0.192`. `hooks.<hook>` may be `off` (or `{managed: off}`): the repository does not wire that hook, `doctor` does not warn for it, `hooks install` writes nothing for it, `hooks verify` does not run it and `hooks run` says it is off. **Why:** `MILE-211`; the maintainer's decision of 2026-12-10: "Yeah, we should add a pre-push-off setting and then I think we should waive the item as superseded by that amendment." | **substantive** |
> | 2026-12-10 | The `managed` bullet now says `declared` means the repository maintains the hook file itself and asserts that the file runs urzua, replacing an unclear sentence; the meaning is unchanged. **Why:** review of PR #828. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 918d45fd8d06 -> e012b6ea8d68. Reason: config.rs: HookManaged gains Off, HookDecl reads the bare word off, and validate_hooks skips an off hook's command check and rejects off with a command; every other key, default and validation the record cites is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 503724c87d6a and e012b6ea8d68 -> 45a63273ed5b; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.195 by this merge, the next number above the higher side's 0.194, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.192 and 0.194, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-10 | Bumped to `0.195`. Adds the creation gate `{type, created, by}` to `authority.gates`: a record the pull request adds whose fields match is a gated change for `diff.decider-required` (variant `gated-creation-without-decider`); an edit in place or a rename is not, an unreadable base copy is treated as new, and the editor hook does not read it. **Why:** `ADR-113` item 3 makes a new waiver of `status.delivery-agreement` on a bug the maintainer's act, and its Consequences plan the engine work in `MILE-409`, which builds it first. | **substantive** |
> | 2026-12-10 | Bumped to `0.196`. A creation gate also gates a record the merge base holds, in place or renamed, whose head copy matches when its base copy did not (an unreadable base copy counts as not matching); an edit of a record that already matched is not gated. A field is matched against every header field of its name in any case, not the exact spelling first, so the gate and a waiver's loader cannot read two different values; the earlier text said it was read "as a waiver's reserved fields are", which was not what the code did. `diff.decider-required` notes, per creation-gated type, how many records it examined and how many matched. **Why:** review of the `MILE-409` pull request: a waiver edited or renamed into a bug delivery-agreement waiver was not gated, and a waiver carrying `rule:` and `Rule:` waived one rule while the gate read the other. | **substantive** |
> | 2026-12-10 | Bumped to `0.197`. A creation gate gates every change to a record whose head copy matches it: added, edited or renamed, whether or not its base copy matched, so extending a gated waiver's `Expires` or rewording its `Reason` needs a decider; a deleted record is not gated. The `info` notice counts the gated records as new, changed into a match or changed while matching. **Why:** the maintainer, 2026-12-10, relayed by the central session, answering the recommendation to gate edits to existing bug waivers: "Yes to all recommendations". | **substantive** |
> | 2026-12-10 | Bumped to `0.198`. The creation gate's description says a record added or changed to match, or changed while it matches, is gated, as `0.197` made it, where it said only a record the pull request adds; and states that the pattern `*` is a glob matching any value without a `/`, not only a literal `*`. No behaviour change. **Why:** the review of pull request 830 found the gate's message and description still said only a new record was gated, and the pattern's reach unstated. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 918d45fd8d06 -> 9a5a7334b723. Reason: Read the diff of each re-pinned file against main since the old pin (MILE-227, `urzua audit` removed), and the claim each record makes about it still holds. config.rs: a configured hook argument vector must start with `check` (the `audit` alias is no longer accepted) and the error message no longer mentions the alias; every other key and error unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Bumped to `0.196`. `fail_on` and the hook argument-vector section name only `check`: `audit` is removed, so neither says `check` has an alias. **Why:** `MILE-227`, `ADR-79`; review of the pull request that removed `urzua audit` found both passages still describing the command. | **substantive** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 503724c87d6a and 9a5a7334b723 -> 455a2e6a862d; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.194 by this merge, the next number above the higher side's 0.193, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.192 and 0.193, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-11 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.195 by this merge, the next number above the higher side's 0.194, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.194, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 455a2e6a862d and 45a63273ed5b -> 5b81b55251f6; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.196 by this merge, the next number above the higher side's 0.195, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.195, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-11 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.199 by this merge, the next number above the higher side's 0.198, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.196 and 0.198, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-10 | Bumped to `0.194`. Documents `section.amendment-dated` and its option `amendment_marker`; it reuses `decision_types` and `appendable_sections`. **Why:** `MILE-88` item 1: the whole-corpus half of the amendment check, which `section.decided-body-changed` cannot give because it judges a diff. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 71e5a1102096 -> 9bf863a91f6d. Reason: Added the section.amendment-dated rule (rules.rs module list, config.rs RuleSetting field and load check); no existing rule, option or text changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 918d45fd8d06 and 9bf863a91f6d -> 9204f8f48f05; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-10 | Bumped to `0.195`. `section.amendment-dated` reports `matched_headings` in its population and warns when decided records were examined and `amendment_marker` matched no heading; the `appendable_sections` load error now says what an unset option means for either rule that reads it. **Why:** a mistyped marker reported `N examined, 0 findings`, a check that ran on nothing. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 9204f8f48f05 -> 91e795924868. Reason: config.rs: the appendable_sections required-option consequence text no longer names an amendment section, and a unit test for section.amendment-dated's load checks was added; no check or option changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 503724c87d6a -> d9c1826501ac. Reason: config.rs: RuleSetting gained the amendment_marker field, ConfigError::InvalidAmendmentMarker, a load check for it and a RULE_OPTIONS entry; the appendable_sections consequence text was reworded; no existing option's behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.196 by this merge, the next number above the higher side's 0.195, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.195 and 0.194, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 45a63273ed5b and d9c1826501ac -> fc0a180e4a27; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.197 by this merge, the next number above the higher side's 0.196, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.196 and 0.195, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 5b81b55251f6 and fc0a180e4a27 -> 13c5a96cd951; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.200 by this merge, the next number above the higher side's 0.199, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.197 and 0.199, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-10 | Bumped to `0.201`. Documents `new.stale_lock_seconds` (5), the top-level `waive` (`title_max_chars` 100, `retakes` 5, `findings_heading` `Findings`) and `migrate` (`max_scanned_bytes` 2097152), each defaulting to the value the command carried before and each with its load errors. Adds the date format, the claim ref namespace and the wording `reverify` writes and parses back to the format invariants, with their reasons. **Why:** `MILE-234`, `ADR-101` amendment of 2026-11-15 (configuration owns behaviour). | **substantive** |
> | 2026-12-10 | Bumped to `0.202`. `waive.title_max_chars` is 1 to 200, the file-name ceiling, and a larger value is a load error; `retakes: 0` is stated to take no number again; `new.stale_lock_seconds` names the two files it guards (the numbering lock with no pid written and the reaper guard) and what a small value risks; `migrate.max_scanned_bytes` is stated not to be a security floor, with the reason. **Why:** `MILE-234` review: a title cut the file system cannot hold failed at the write, and the lock and scan-size text left the effect of a small value and the floor question unstated. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 918d45fd8d06 -> 5dca4eb6a2a6. Reason: MILE-234 read the diff of each pinned file: config.rs: gained the WaiveDecl and MigrateDecl keys, new.stale_lock_seconds, their load checks and tests; no existing key changed. The pinned claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 5dca4eb6a2a6 -> 04e8ccbd5a87. Reason: MILE-234 read the diff of config.rs since the previous pin: a ceiling of 200 on waive.title_max_chars (WAIVE_TITLE_MAX_CHARS_CEILING), its load error and test; the merge of main brought no change to the file; no existing key changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Bumped to `0.203`. `migrate.max_scanned_bytes` is stated to list each file it skips (`unscanned`, `SPEC-14`), and the `waive.title_max_chars` ceiling is stated as sound for a type prefix under 38 bytes. **Why:** `MILE-234`: a file skipped without a word, and a ceiling stated as if it held for any prefix. | **substantive** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 04e8ccbd5a87 -> 887626256b26. Reason: MILE-234 read the diff of config.rs: a comment on the title ceiling only; no code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 503724c87d6a and 887626256b26 -> 2a1d700134bb; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. This merge set no `Version` that survives: the branch's own `Bumped to` rows were renumbered above main's highest when main was merged again, so the number this row once stated is superseded. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-11 | Bumped to `0.204`. The `waive.title_max_chars` ceiling is stated as conservative (safe for a type prefix under 38 bytes, a longer one can overflow at or below it) instead of as failing for every prefix; `migrate.max_scanned_bytes` is stated to list every tracked file the run did not search under `unscanned` with a `reason`, not only the files over it (`SPEC-14`). **Why:** `MILE-234` review: the ceiling claim was wrong for a short prefix, and an unreadable file, a file that is not UTF-8 and a symlink were skipped without a word. | **substantive** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 2a1d700134bb and 45a63273ed5b -> 86e26e08bbca; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. This merge set no `Version` that survives: the branch's own `Bumped to` rows were renumbered above main's highest when main was merged again, so the number this row once stated is superseded. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-11 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): Main's `0.195` to `0.199` and this branch's `0.196` to `0.199` collided, so the branch's `Bumped to` rows are renumbered `0.200` to `0.203` and the `Version` is set by the `0.204` row below; no row claims a number another row claims. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-11 | Bumped to `0.205`. The `waive.title_max_chars` ceiling is stated exactly: for the default `PREFIX-N-slug.md` name it holds a type prefix of 40 bytes or less (the number, two hyphens and `.md` take 15 of the 55 bytes left), not under 38, and a declared `identity` pattern is not covered; the sentence that a larger value "would fail there for every prefix" is replaced by the load error's real reason. **Why:** `MILE-234` review round 5: 255 - 200 = 55 and 55 - 15 = 40, and the ceiling sentence contradicted the `conservative` sentence before it. | **substantive** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 86e26e08bbca -> 3eb021dc5049. Reason: MILE-234 round 5 read the diff of config.rs: a doc comment on WAIVE_TITLE_MAX_CHARS_CEILING states the exact bound (a default-name prefix of 40 bytes or less); no code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 3eb021dc5049 and 5b81b55251f6 -> 0298d98fc0ec; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. This merge set no `Version` that survives: main's `0.199` is the highest of its rows, and the branch's `Bumped to` rows are renumbered above it, so the number this row once stated is superseded. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-12 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): Main's `0.200` and this branch's `Bumped to` rows `0.200` to `0.204` collided, so the branch's rows are renumbered `0.201` to `0.205` and `Version` is set to `0.205`; no row claims a number another row claims, and the earlier row that states the renumbering to `0.200`-`0.203` is superseded by this one. **Why:** merging origin/main into `mile-234` took main's `0.200` row; a person's row is never rewritten, so the numbers of the branch's own rows moved and this row says so. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 13c5a96cd951 -> f5b63b76b159. Reason: Read each pinned file's diff against origin/main: the merged files are main's current content plus MILE-234's own change only (config.rs waive/migrate/new authoring keys, waive.rs, migrate_filenames.rs, new_refs.rs and their tests, and SPEC-3, SPEC-12, SPEC-25 prose); main's changes in the same files were merged unchanged and the claims still hold **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.192`. Documents the opt-in rule `document.resolution` and its required `documents` option: the root documents it reads, a record id cited in one and a relative link in one resolving as `citation.resolution` and `embodiment.locator-exists` resolve, and a declared document that is not tracked and present being a finding. **Why:** `MILE-37`: a renamed, renumbered or deleted record a root document names was caught by no rule. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 71e5a1102096 -> f27d0fdf8f95. Reason: Read the diff of each pinned file against main; the claim still holds. check.rs: SourceInputs and the run context gain document_sources, read when document.resolution is selected, and nothing else in the run changed. rules.rs: declares and re-exports the root_doc module. config.rs: RuleSetting gains the optional documents field, RULE_OPTIONS the documents entry, and normalize_rule_paths normalises it; no existing option, parse or default changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs` f7be8de7725f -> c526587db161. Reason: Read the diff of own_config_integration.rs against the earlier pin: NOT_YET_RELEASED now lists document.resolution, because the latest release rejects a rule key it does not know and the repository's own config declares the rule once a release carries it; no assertion changed and the claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.193`. The `document.resolution` section states that absolute `/…` links and HTML `<a href>` and `<img src>` are not read, that a declared document that is a symlink or not valid UTF-8 is counted `unreadable` and named in a warning, and that a citation matching `external_ids` is eligible and unexamined. **Why:** `MILE-37` review: each was true of the rule and unstated. | **substantive** |
> | 2026-12-10 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) 918d45fd8d06 and f27d0fdf8f95 -> 3453b22cac63; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-10 | Bumped to `0.194`. The `document.resolution` section states that a link naming the repository root itself (`.`, `./`, `docs/..`) resolves, and that one climbing above it does not. **Why:** `MILE-37` review: such a link collapsed to the empty path, which is no tracked path, so a valid link was reported. | **substantive** |
> | 2026-12-12 | Bumped to `0.201`. Merged main's `0.200` with this branch's `document.resolution` section; no passage was reworded. **Why:** `MILE-37`: the branch's `0.192` to `0.194` revisions and main's collided on the same version numbers. | **structural** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 13c5a96cd951 -> fb61e5183150, `rust/crates/urzua-cli/tests/own_config_integration.rs` f7be8de7725f -> c526587db161. Reason: Merged origin/main into the MILE-37 branch and read the diff of each pinned file against origin/main; every difference is this branch's additive document.resolution work and the claim still holds. discovery.rs: adds read_document_sources. catalog.rs: adds RULE_DOCUMENT_RESOLUTION. config.rs: RuleSetting gains the optional documents field, RULE_OPTIONS the documents entry, normalize_rule_paths normalises it. rules.rs: declares and re-exports root_doc. runner.rs: RuleCtx gains document_sources. check.rs: SourceInputs and the run context gain document_sources, read when the rule is selected, plus unread_document_notice. folder.rs: markdown_link_targets delegates to markdown_link_targets_at, which also returns each target's line; targets and order unchanged. table.rs: adds the document.resolution RuleDef (with judges_no_type for main's new judged_types field) and tracked_presence, which citation.path-exists now calls; behaviour unchanged. own_config_integration.rs: NOT_YET_RELEASED lists document.resolution; no assertion changed. SPEC-3 and MILE-189 changed only by main and this branch's appended revision rows and version bump. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/config.rs` (Realized-by) f5b63b76b159 and fb61e5183150 -> 3193abd24ef8; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.206 by this merge, the next number above the higher side's 0.205, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.201 and 0.205, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-12 | Bumped to `0.206`. Merged main's `0.205` (`MILE-234`) with this branch's `document.resolution` section; no passage was reworded. **Why:** `MILE-37`: main published `0.202` to `0.205` while this branch's merge was open. | **structural** |
> | 2026-12-14 | Bumped to `0.207`. Adds `harness.guardrails.editor-hook.output`: a `level` (`silent`, `short`, `verbose`; default `short`) and seven parts that each override it. **Why:** `MILE-426`: the editor hook spent about 1,000 characters of the agent's context on a passing edit and sent each warning twice; the maintainer's direction, relayed by the central session on 2026-12-14 (ref 3664): "short by default, configurable". | **substantive** |
> | 2026-12-14 | Bumped to `0.208`. `editor-hook.output`'s `system_message` row: a report carrying the embodiment-drift or pending-pair note reaches the person whatever `system_message` says (review of #850). | **substantive** |
> | 2026-12-14 | Bumped to `0.209`. Adds `harness.guardrails.post-command.output`: a `level` (`silent`, `short`, `verbose`; default `short`) and the parts `findings`, `detail` and `repeat`; lists `.urzua/cache/post-command-said.json` among the format invariants. **Why:** `MILE-427`: the post-command hook told the agent NOT judged after every command from inside a broken submodule, and repeated the file-cap note on every command; the maintainer's direction, relayed by the central session on 2026-12-14: hook output "must be FULLY configurable and SHORT by default", and (ref 3712) "configurable, but correct by default". | **substantive** |
> | 2026-12-14 | Bumped to `0.210`. `post-command.output`: `git status` compares a submodule's pointer and does not look inside it, so a moved pointer is still reported. **Why:** `MILE-427`, an independent review of #854. | **structural** |
> | 2026-12-14 | Bumped to `0.211`. Adds `harness.update_command` (one line, no control character, U+2028/2029 or backtick) and `harness.guardrails.session-start.output.version` (`off`, `info` or `warning`; default `warning`, today's behaviour): `info` tells the agent alone, uncounted; `off` drops the line. **Why:** `MILE-428`: the maintainer asked to "turn it off or change its level" (relayed by the central session, ref 3736 correction), and to show a repo-set update command. | **substantive** |
> | 2026-12-15 | Bumped to `0.212`. Adds `schedule.require_priority` and `schedule.max_in` and their rules `schedule.priority-missing` and `schedule.priority-cap`, both `warn` and on only where a type declares the key, with load errors for an undeclared status, a value not in `priority_order`, a non-positive cap and either key without `priority`. **Why:** the request, relayed by the org orchestrator on 2026-12-15 as "Roadmap hygiene, from the user (we are losing track)", for an opt-in way to hold a repository to stating priorities, none of this repository's Planned milestones carrying one; and the maintainer's decision 3813: "Yeah, I think we should have permissive by default, and they can opt in for more strictness." | **substantive** |
> | 2026-12-15 | Bumped to `0.213`. `authority`: `status.decider-group-needed` names the decider group and logins a gated status move needs, read from a committed table. **Why:** `MILE-391`, implementing `ADR-109`'s needs-group finding for garita's adapter. | **substantive** |
> | 2026-12-15 | Bumped to `0.214`. `protected-paths` defaults to `on_unjudged: allow`: an agent's edit it cannot judge goes through with a report, and a repository opts in to refusal with `on_unjudged: deny`; `acceptance` stays at `deny`. **Why:** `BUG-289`, the engine brought in line with `ADR-114` item 2; decision 3813, superseding decision 3778 (the maintainer in chat, 2026-12-15: "Yeah, I think we should have permissive by default, and they can opt in for more strictness."). | **substantive** |
> | 2026-12-15 | Bumped to `0.215`. Names the case `protected-paths`' allow default opens: while the configuration fails to load, an agent's edit-tool write to the configuration, an `authority` path or a file the harness keeps is reported, not refused, unless the guardrail sets `on_unjudged: deny`. **Why:** review of #862; `BUG-289`, decision 3813. | **substantive** |
> | 2026-12-16 | Bumped to `0.216`. Adds `harness.guardrails.protected-paths.judge` (`command`, `timeout_s`, `on_error`: `escalate` or `refuse`, never `allow`). **Why:** the maintainer's decision 4282 (2026-12-16, relayed by central): "judged protected-path edits NOW ... Freeze lifted for this. Build in urzua's harness.", and decision 4297 (2026-12-16): "yes, the CI decider gate accepts protected-path edits the judge allowed. Escalated or unjudged edits still need a decider."; `ADR-109`, amendment of 2026-12-16 "decision 4282 builds the judge call in urzua's harness now"; built by `MILE-439`. | **substantive** |
> | 2026-12-16 | Bumped to `0.217`. `protected-paths.judge`: a `command` that names a file in the repository runs it as committed (`HEAD` at edit time, the merge base in CI), not as the work tree holds it. **Why:** the first review of pull request 891 found that a judge script read from the checkout let a change decide its own judgement (`MILE-439`). | **substantive** |
> | 2026-12-21 | Bumped to `0.218`. Removes the `hooks` key that chose what a hook does when urzua cannot run; a configuration that still names it is refused as an unknown key under `hooks` (exit 2), and what a hook does then is not configurable. **Why:** A hook that cannot run urzua reports and lets the action through, with no key, flag or variable to turn that into a block: `ADR-107` item 2 (the key, `URZUA_HOOKS_ON_NOT_RUN` and the `hooks run` exit code 3 are removed, no replacement), kept by `ADR-114` item 1, and the agent CLI contract's RFC-9 section 4, which forbids anything changing a declared `cannot_run` posture; `MILE-368`. | **substantive** |
> | 2026-12-21 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 3193abd24ef8 -> 9fdd15692c3f. Reason: config.rs: HooksDecl loses the on_not_run field and the HookOnNotRun enum (the removed hooks key), so a configuration naming it is an unknown key under hooks; no other config behaviour changed, so the pinned claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Bumped to `0.219`. Documents `statuses.delivery.items.superseded` (`status`, `waiver_category`): the opt-in terminal `success` status for a delivered record whose every item a decision superseded, the move `fix` makes, the error `check` reports and the load errors. **Why:** `MILE-422`, `ADR-117`; the maintainer's decision 4618 (2026-12-22): "Yes, we should add superseded. It absolutely needs to be in there."; a configuration that omits the key is unchanged. | **substantive** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 9fdd15692c3f -> 2d69e326f517. Reason: config.rs: load checks a type's statuses before its schedule, so a statuses mistake is named itself (BUG-304); the same configurations are accepted and refused **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Bumped to `0.220`. Documents `statuses.superseded`: the status that means replaced, how a type's one or two supersession link fields are read, what accepted and was accepted mean, the rule the key turns on, the level of a proposal's one-sided link and the load errors. **Why:** `MILE-440`, `ADR-117` parts 1, 3 and 5; the maintainer's decision 4618 (2026-12-22): "Yes, we should add superseded. It absolutely needs to be in there. We need to be able to supersede decisions."; a configuration that omits the key is unchanged. | **substantive** |
> | 2026-12-23 | Bumped to `0.221`. `statuses.superseded`: enable reciprocity with it, a shared pair is read by direction once either type declares it, a two-way claim gets no guessed field, two accepted records are reported only when both types declare it, a move `transitions` forbids is not suggested, and the editor hook lets the replacement be accepted first. **Why:** the review of pull request 923; `MILE-440`, `ADR-117`. | **substantive** |
> | 2026-12-23 | Bumped to `0.222`. `statuses.superseded` names the command that writes a supersession, `urzua supersede`. **Why:** `MILE-43`, `ADR-117` parts 2 and 5; the maintainer's decision 4618 (2026-12-22): "We need to be able to supersede decisions. I approve that. I ask for it." | **substantive** |
> | 2026-12-23 | Bumped to `0.223`. A status or an `embodiment` state name that holds a line break or another control character is refused at load. **Why:** `urzua fix` writes these values into one header line, and such a value made it panic or write a header nothing could read. | **substantive** |
> | 2026-12-24 | Bumped to `0.224`. `authority.decider_table`: how the base's configuration is read. The path is placed in the repository with symbolic links resolved and read at the merge base through the base's own links; a base copy that exists and cannot be read refuses the run (exit 2) where a warning and the head table stood; a file outside the repository is judged as the caller's copy, with what the caller has to guarantee. **Why:** `BUG-312`: a configuration named through a symlink was read as outside the repository, so the pull request's own table said who may decide. The refusal changes a sentence of `ADR-89`'s amendment of 2026-11-09, whose own amendment waits for the maintainer. | **substantive** |
> | 2026-12-24 | Bumped to `0.225`. Reading the base's configuration: the caller's path is asked of the merge base's tree, not the checkout's; a base with nothing at the path is not a base with no configuration while its default file declares `authority`; a base copy that is present and cannot be read refuses whatever the head declares; the caller's guarantees gain the working directory. **Why:** the security review of pull request 928: a `..` through a link the change controls, and a head with no `authority`, passed. `BUG-312`. | **substantive** |
> | 2026-12-24 | Bumped to `0.226`. Reading the base's configuration refuses less: a file the repository links to and does not hold is judged as it is while the change leaves the way to it alone, and a link at a path the base did not have does not make a relative path suspect. It refuses one thing more: a link the change moves above the directory urzua runs in. The caller's guarantee about the working directory covers a link to anywhere. `acceptance.in_session: ask` refuses a write another gate covers under another name of its path. **Why:** the second security review of pull request 928. `BUG-312`, `BUG-314`. | **substantive** |
> | 2026-12-24 | Bumped to `0.227`. Reading the base's configuration is written as the steps urzua takes, in order, and says what a relative path is not protected from; an untouched default outside the repository is judged; a link that passes a moved place is followed step by step; the notices say when they appear; an absolute path is the only remedy named for a moved working directory. **Why:** the third security review of pull request 928. `BUG-312`, `BUG-315`. | **substantive** |
> | 2026-12-24 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.227 by this merge, the next number above the higher side's 0.226, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.226 and 0.223, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-24 | Bumped to `0.228`. Reading the base's configuration: with nothing at a relative path, only a moved place on the way to the file refuses; an untouched default that cannot be read refuses; the caller has to run urzua at the repository's root as well as give an absolute path. **Why:** the fourth review of pull request 928. `BUG-312`. | **substantive** |
> | 2026-12-28 | Bumped to `0.229`. `required: false` says that a record may have no log, not that a log it has is passed over: the row is appended where there is one, and a notice names each record written without one. **Why:** `BUG-325`: a log `fix --rebaseline` had started got no row from the next `fix --apply`, and nothing said so. | **substantive** |
> | 2026-12-28 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 2d69e326f517 -> dda794c33eef. Reason: config.rs: the doc comment of RevisionLogDecl says that required: false lets a record without a log be written, and that a log that is there takes its row; no code changed (BUG-325). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Bumped to `0.230`. Adds the top-level key `check`, whose `form` chooses the form of the check report. **Why:** `MILE-321`: a repository read mostly by agents declares the short report once. | **substantive** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` dda794c33eef -> 818643401e68. Reason: check.rs, main.rs, report.rs and config.rs: check gains --form and the check.form key, and Finding::blocks replaces check's private test of what blocks; the full report is the same bytes (MILE-321). fix.rs, graph.rs, migrate.rs, property.rs and type_scope.rs: the key's default in test configurations. record.rs: harness record asks check for the compact form. explain_types_integration.rs: names the key **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Bumped to `0.230`. `hooks.print_success` prints the check's report as one JSON line instead of a sentence. **Why:** `MILE-368`: a git hook that runs urzua prints urzua's own report and nothing else (`ADR-107` item 1). | **substantive** |
> | 2027-01-01 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.231 by this merge, the next number above the higher side's 0.230, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.230, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2027-01-01 | Bumped to `0.232`. A git hook prints the compact form of the check's report unless its arguments name a form. **Why:** `MILE-321`: the full report of a refusal in this repository is over 70 KB on one line, and an agent's terminal cuts off the finding that blocked. | **substantive** |
> | 2027-01-01 | Bumped to `0.230`. The load error for a status gate on a type with no `statuses.values` names that key and the statuses the type's records use. **Why:** `MILE-442`: the refusal was right and did not say what to add. | **substantive** |
> | 2027-01-01 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.233 by this merge, the next number above the higher side's 0.232, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.230 and 0.232, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
