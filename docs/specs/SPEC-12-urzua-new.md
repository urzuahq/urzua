---
Stable-Id: 01M6R3NK5C0WX34AQKF79DQDS5
Version: '0.48'
Date: 2026-09-07
Status: Shipped
Embodiment: Verified
Realized-by: code:rust/crates/urzua-cli/src/commands/new.rs@sha256:f33bbc3e5237853fe8baf066e42b4104e786dc17f2d8661cbef8413ee1cb5598, code:rust/crates/urzua-core/src/new_record.rs@sha256:c3897c3a95cbd26a9cb5d9780ac6980fa29541129b444d67a99e7631479a51c7, test:rust/crates/urzua-cli/tests/new_integration.rs@sha256:e25c6bfd1efb4450ea25e70da2703a41e423deb210d4410f4534f1ed7f13fb3b
Author: beauwilliams
Subject: '`urzua new` -- generating a record''s initial content with a real stable ID assigned.'
Implements: ADR-27
Parent: SPEC-1
---
# SPEC-12 — `urzua new`

## Purpose

Creates a record from the type's configuration with a stable ID assigned. Never asks the author to
pick a number. Fills in only what the tool can compute; every decision a human makes stays the
template's own placeholder text for a human to pick, and the report lists those fields to fill.

## How a record is built

The header is always synthesized as YAML frontmatter from the type's `required_fields`, the only
header shape `new` writes (the `blockquote` and `bold-list` shapes were removed, `MILE-85`): every
configured field is emitted as a frontmatter key (see "A field `new` has no value for" below), so the
config alone drives what an author has to fill in. Fields `new` can compute are filled: a freshly generated `Stable-Id`, the date and
author fields (`relation_fields.date`/`author`, default `Date`/`Author`; the author resolved the same way `fix --apply` resolves an identity: `gh api user` wins even over an
explicit `--by`, which wins over `git config user.name` -- SPEC-8's identity tiering, reused rather
than redesigned), and the type's status field, which starts at the first of the type's
declared `statuses.initial`, or at the first of `statuses.values` when the type declares no `initial`
(`MILE-151`, `BUG-199`). The report's `status_from` says which: `{field, value, source, other_initial}`,
`source` being `statuses.initial[0]` or `statuses.values[0]` and `other_initial` the remaining declared
initial states, so a caller sees when the choice among several was made for it; `null` when the type
declares no `statuses` or does not require its status field. The choice is one core function
(`new_record::scaffold_status`), which `urzua explain --types` also calls for its `new_writes`, so the two
cannot disagree. That is the vocabulary's entry state rather than a
decision, so moving a record on from it stays a human's; a type that declares no `statuses` leaves
the field blank. A type may also name the field that takes the record's title
(`relation_fields.title`, a spec's `Subject`) and the version a record starts at
(`revision_log.version_bump.initial`, written into the `version_bump` field, a spec's `Version`), so a
scaffold does not fail `field.quality` on a required field the tool could fill (`MILE-74`). Every
other field is a decision a human makes and is written as the next section says.

## A field `new` has no value for (`MILE-322`)

`new` never invents a value. A field it has no value for is written empty (`Kind:`, nothing after the
colon: the same YAML null as `Kind: null`, read the same by every rule), required or optional, whenever
the type's header carries the field; the set and order of fields `new` writes is unchanged, so an
author fills an optional field without adding a line. `new` never writes `—` on the author's behalf
(it asserts "deliberately no value") and never copies a template's prose into a header field. The date,
author and status are filled only in a field the type requires; a field only the template lists is
written empty like any other, except as the next paragraph says.

A template header line whose value lists options is the exception: `new` writes the first option, in
any field, so a repository decides a field's starting value in its own template and the engine names
no field. A value lists options when it has two or more `|`-separated parts and every part is a single
token (no whitespace) that is not template text: not blank, not read as a placeholder or pending marker by the type's vocabularies (its
`statuses.placeholders` and `statuses.pending`, else the built-in words, `pending` and a `NNNN`
reference such as `RFC-NNNN`), and not wrapped in `<>` or backticks, a whole value included
(`<a | b>`). `P2 | P0 | P1 | P3` yields `P2`; `Not started | Specified`,
`<value> | other`, `` `a` | `b` `` and prose with a `|` in it yield nothing, and the field stays empty
and in `to_fill`. `N/A` and `RFC-N` are values, as `classify` reads them. A field the type declares a
vocabulary for (`field_values`) takes the first option only when the vocabulary lists it. A field
`new` does not decide never takes an option: the status field (which keeps its configured start,
`statuses.initial`, else the first of `statuses.values`, and stays empty when the type does not require
it), the fields of the type's other relation roles (the embodiment state and locator, the
supersession), and any field a status rule sets by an act of deciding: a `statuses.require` rule whose
`when` leaves out the status the record starts at (an ADR's `Deciders`, required only at `Accepted`),
or a `statuses.forbid` rule whose `when` names it (a rule with no `when` applies at every status, the starting one included). A field required at the starting status keeps its
default. The option is a starting value, not one `new` decided: the report
lists it in `option_defaults`, `explain --types` lists it under the type's `template`, and neither
`header.scaffold-mismatch` nor `harness record finish` holds the author to it. Decided by the
maintainer, option c of the template-defaults choice (decision ref 4049); the exclusions and the
vocabulary rule are the builder's, pending maintainer review.

Accepted by the maintainer on 2026-11-17, in his words: "leave it empty and tell the agent what to
fill ... that means it doesn't get filled with data that shouldn't be in there. The agent should
explicitly have to fill in data that needs to be filled."

The rest of this section is decided by the builder, pending maintainer review.

The report's `to_fill` lists each such field as `{field, required, hint, allowed, if_empty}`:
`required` says whether the type requires it; `allowed` is the list the type declares for it in
`field_values`, or `null`; `hint` is that list in `field.quality`'s form (`allowed: a, b`) when there is
one, else the template's text for the field (`feature | bug | chore`), or `null` when the template has
none or its text is a dash or a built-in placeholder word (`TBD`, `name(s)`), which would invite the
author to write what `field.quality` reports; `if_empty` says what leaving the field empty means where
the configuration decides it (a suppression type's `Expires`, and the fields its `permanent` entries
read), else `null`. `next_action_reason` names the required fields as required and the optional ones
as optional, each with its `if_empty` meaning; when the record needs no staging, `next_action` is
`urzua check <path>`.

`new` followed by `git add` and `check` then reports, for a field `new` wrote, only the true
`field.quality` finding on an empty required field ("field 'Kind' is empty", naming the allowed
values when the type declares `field_values` for it). An empty optional field draws no finding from
any rule that only judges it: it names no reference, no date and no vocabulary value, so
`header.pointer-field-clean` does not report an empty optional pointer field; a required pointer field
left empty is still reported by `field.quality`. A field whose emptiness would widen what is allowed is
the exception: a present but empty `Expires` on a suppression record (`Expires:` or `Expires: null`)
leaves the record without effect, so it suppresses nothing and is reported as expired, saying the
expiry is empty and must be filled or the line removed, as releases 0.4.7 and 0.4.8 already treated
it; an absent `Expires` line keeps its meaning. An empty value written by hand behaves the same.

If a checked-in template exists (`.urzua/templates/<type>.md`), its body scaffolding (the H1 and the
sections beneath the header) is appended under the synthesized header; the template's own header, in
whatever shape, is never used as the header, but the field names it lists are read (see below) (`BUG-3`: the configured `header_shape` wins unconditionally over a
leftover template).

A type declaring `header_shape: none` has nowhere to write a `Stable-Id`, so `new` refuses it
(`ADR-50`).

## The declared identity pattern and field set (`MILE-151`)

`new` reads the same declarations `check` does, so a generated record passes the type's own rules
without an edit:

- **Identity.** A type that declares `identity` (`SPEC-3`) is numbered by that pattern, not by the
  `TYPE-NNNN-slug.md` convention: the next number is one past the highest `number` the pattern reads
  from a file in the directory. The file name is `PREFIX-NUMBER-slug.md` with the number zero-padded
  to the narrowest width the pattern accepts (`\d+` takes none, `\d{4}` takes four), and the H1 opens
  `PREFIX-N` with the number padded to that same width (`ADR-0044`), derived from the file name written
  beside it so the two ids agree (`BUG-188`); the title form the declaration implies (`RFC-44`). A regular
  expression cannot be run backwards, so the name is kept only if the pattern reads it back as the
  type's prefix and the number; a pattern no such name fits is a refusal naming the pattern, before
  anything is written. A type with no `identity` is numbered and named exactly as before.
- **Template fields.** A field the template's header names beyond the type's `required_fields` is written
  as the section above says when the type declares it (`known_fields`, or any field when none is declared), so the record starts
  with the fields the template meant it to carry (`BUG-188`). A template field the type does not declare is
  left out, since it would only trip `header.field-set-consistency`.
- **Field set.** `Stable-Id` is always written (ADR-21: every record type gets one). When the type
  declares a closed field set (`known_fields`) that does not list it, the declaration contradicts
  ADR-21 and `header.field-set-consistency` will report the new record; `new` does not hide that by
  omitting the identity. It writes the `Stable-Id` anyway and adds a warning notice naming the
  inconsistency and the fix (add `Stable-Id` to the type's `known_fields`).
  A type that lists `Stable-Id` under `required_fields` gets the generated value there, once; it is
  never written as a blank required field.

## Display-number assignment

A type whose directory does not exist yet is numbered from 1 and the directory is created when the record is written; `new` says so in a `notices` entry (subject `numbering`), and writes nothing to stderr. The same holds for a declared `extra_dirs` entry that does not exist, and the identity and fetch notices are in `notices` as before.

Scans the type's directory for the highest existing numeric prefix and takes the next integer —
**never reused**, even if a number was deleted, since a cross-reference elsewhere may still assume
the old numbering held (the same reasoning RFC-13 argues for vacated numbers generally, applied here
as prevention: `new` never manufactures the collision RFC-13 exists to describe after the fact).

**Other refs are consulted too (MILE-89).** After the working-tree scan, `new` also lists the type's
directory on every local branch and remote-tracking ref (`refs/heads/*`, `refs/remotes/*`) and takes
one past the highest number found anywhere. Each number above the working tree's own highest that
another ref already uses is reported in the `skipped` list of the report (below), never on stderr. This is git only, with
no network and no `gh`: **a ref that was never fetched into this clone is invisible**, so a branch
or PR known only to the remote can still collide -- run `git fetch` first, and still check open PRs
before opening one. If git cannot be read (git missing, `.git` unusable), `new` numbers from the
working tree exactly as before and says so in a warning notice (subject `new.numbering`); it never silently skips the check. The query is
one `for-each-ref` plus one `ls-tree` per distinct commit: it reads a single directory tree per tip
and knows which ref each name came from, where `git log --all --name-only` walks all history and
cannot attribute.

**Open pull requests are consulted too, opt in (`ADR-93`, `MILE-89`).** With `new.check_open_prs: true`
(`SPEC-3`) `new` goes further than local refs. Absent or false, none of this runs: `new` behaves as above and
touches no remote.

- **The fetch.** `git fetch --no-tags --quiet <remote> '+<pattern>:refs/urzua/pr/<segment>/*'` for each entry
  of `new.pull_ref_patterns` (default `refs/pull/*/head`, GitHub's layout; another host names its own, such as
  GitLab's `refs/merge-requests/*/head`), from `new.remote` (default `origin`). Plain git: no `gh`, no
  GraphQL, and git's own credential helper does any authentication (a prompt is never shown). Each pattern has
  its own namespace so two patterns that both yield `123` cannot overwrite each other: `<segment>` is the
  remote's name when one pattern is configured and the pattern's zero-based index when several are. Every
  reader (numbering, `identity.open-pr-collision`) reads all of `refs/urzua/pr/` recursively, so a segment left
  by an earlier layout only reserves more numbers, never fewer. A hung fetch is killed after
  `new.fetch_timeout_seconds` (default 30). `--filter=blob:none` is not used: it turns a clone into a partial
  clone (it sets the remote's `promisor` configuration), which a numbering command must not do, and only trees
  are read either way.
- **What it sees.** Every pull request the host publishes a head ref for, forks included, **open, merged and
  closed alike**: plain git sees no state. A merged pull request's number is already on `main`. A closed,
  unmerged one keeps its number reserved, which leaves a gap in a sequence and never a duplicate; the cost is
  bounded by a project's abandoned pull requests and is the price of not calling an API. Numbering skips every
  number found under `refs/urzua/pr` or on any branch, as above, and names the refs that held it.
- **A lock serializes runs.** `<git-common-dir>/urzua-new.lock` (the git common directory, so linked worktrees
  share it) is created with `create_new`, holds the owner's pid, and is held from numbering through the file
  write; the type's directories are read under it. A second run waits, retrying for `new.lock_timeout_seconds`
  (default 10), then exits 2 naming the lock's path and holder pid. A lock whose pid is gone is removed. The
  fetch runs before the lock is taken, so the network is not held under it.
- **Every worktree is scanned.** While holding the lock `new` also lists the type's declared directories in each
  tree `git worktree list --porcelain` names, untracked files included, and skips any number found there, so a
  record just created and not yet committed in a sibling worktree is seen (a directory listing per worktree, no
  git object reads). A listed worktree whose directory is missing is skipped with a notice. **Separate
  clones remain a limit**: two clones share neither the lock nor a worktree list, so an untracked record in
  another clone is undetectable, and the fetch cannot see it either; an info notice says so.
- **Offline is never a failure.** If the remote is missing, the fetch fails or it times out, `new` numbers from
  the local refs it has, including `refs/urzua/pr/*` left by an earlier fetch, and adds a warning notice
  (subject `new.pull-refs`) naming the reason and that a number claimed on an unfetched pull request will not
  be seen. Exit is `0`.
- **The report says what was used.** `pull_refs` is always present: `fetched` (bool), `reason` (`null` when
  fetched; `disabled`, `offline` or `timeout`), `remote` (`null` when disabled), `refs` (the count under
  `refs/urzua/pr`, fetched now or earlier), `worktrees_scanned`, and `skipped_numbers`, a list of
  `{number, held_by}` naming the refs or worktrees that held each number skipped.
- **The skipped numbers are in the report, not on stderr (`ADR-93`, Amendment of 2026-11-07).** `new`'s JSON has
  a top-level `skipped` list, always present and empty when nothing was skipped, with one `{number, reason}`
  entry for each number and reason: `open-pr <ref>` when a ref under `refs/urzua/pr` holds the number (the full
  ref name), `worktree <path>` when a sibling worktree does, and `local` when a local branch or remote-tracking
  ref does (one entry however many such refs hold it; `pull_refs.skipped_numbers[].held_by` names them). It is
  ordered by number, then open pull requests, worktrees and `local`, then by text. When the pull-request check
  is off, `pull_refs.reason` is `disabled` and only local refs were consulted. Nothing about a skipped number
  is written to stderr.
- **Never reused still holds.** This only widens the set of taken numbers, with pull refs and sibling
  worktrees; it never frees one (`ADR-27`).

**Nested folders (`MILE-254`).** For a type declared `recursive` (SPEC-3), every scan above reads
the nested folders of each directory as well: the working tree, each other ref's tree (`ls-tree -r`
of the directory's tree, once per distinct tree) and each sibling worktree. Numbers are read from file
names wherever they sit, so one namespace spans every folder.

**Where the record is written.** In the type's `dir`, or in `--in <folder>` (repository-relative, or
relative to the working directory): a folder the type owns, which is one of its directories or, for
a recursive type, a folder beneath one. Any other folder is a usage error (exit 2) naming the type's
directories, reported before numbering and before anything is written; a missing folder is created.

**A type whose id is its name (`identity: {from: name}`, `ADR-112`).** `urzua new <type> <title>
--name <name>` writes `<name>.md` and assigns no number: `display_number` is `null`, and `name`
reports `{id, source}`, `source` `given`. Without `--name` the name is derived from the title as a
file name slug is (lowercased, every run of other characters one hyphen, none leading or trailing),
and `source` is `derived`. A name outside the grammar (lowercase letters, digits and hyphens, not all
digits), given or derived, is a usage error (exit 2). A name the type already holds in any of its
directories is refused (exit 2) naming the record that holds it, with a `next_action` of the same
command with `--name <name>` to fill; a name is never suffixed to make it unique. A `Stable-Id` is
still assigned, the H1 is the title alone, and a declared `identity.field` is written with the name.
`--name` on a numbered type is a usage error. Agents always pass `--name`.

Filenames emitted going forward carry the type's prefix (`ADR-38-slug.md`, ADR-36); legacy
`NNNN-slug.md` filenames are never renamed and resolve identically forever.

A title that yields an empty filename slug (empty, whitespace, or only non-ASCII characters) is an
error, reported before anything is written and without consuming a number: a slug-less filename is not
one the numbering scan recognises, so the number would be reissued (`BUG-167`).

## Output

Stdout is the JSON report (ADR-23/46): `path`, `display_number`, `stable_id` (always populated), `pull_refs` (always present, see above), plus an optional
`notices` array (ADR-46) carrying non-fatal observations -- e.g. an explicit `--by` diverging from
the identity `resolve_identity` actually used -- omitted entirely when empty. `new` still does not
echo the generated content back; the caller reads the file at `path` if it needs to.

## Purity boundary

`urzua-core::new_record` is the pure render layer (`scaffold_record`, `render_synthetic_yaml`),
following the same pure-render/impure-caller split as `fix.rs`: the CLI resolves identity, reads the
template file, scans the directory for the next number, and writes; `new_record`'s own functions
take content and parameters, returning a string.

`scaffold_record` is the record scaffold shared by every command that creates a record from a type:
given the type's declarations, the file name, number, stable id, author and date, and the template's
text when there is one, it returns the synthesized header, the H1 and the template's body. `new` calls
it, and `waive --from-report` (`MILE-205`) does, so the scaffold has one definition and a record either
command writes has the same shape.

`ScaffoldSpec` carries what a caller may add to that scaffold: a value for the `Reason` and `Expires`
headers, further `(field, value)` header pairs written over a blank value or after the type's own
fields, a first revision-log row laid out by the log's own header (`ADR-94`) and text appended after
the template's body. `ScaffoldSpec::plain` builds the spec `new` uses, with none of them, so `new`'s
output is unchanged.

## Comparing a record with the header `new` writes (`MILE-103`)

`scaffold_record` is pure, so the header `new` would write for a record can be recomputed after the
fact, and the opt-in `header.scaffold-mismatch` rule (`SPEC-2`) does: under `check --base` it
re-renders the header of each added record from the run's configuration and the type's template, with
the record's own number, title, `Stable-Id`, author and date, and compares the fields `new` decides (which
exist, their order, and the value each starts at). A field the scaffold leaves empty, as `new` writes
it, may be filled in or left out; nothing else may differ, so a record made by `new` and then filled
is not a mismatch. A record an older `new` wrote with `Field: null` compares the same, since both read
as empty. `new` carries no stamp or marker for this (a stamp is forgeable and changes the
record), and nothing here changes what `new` writes.

`scripts/replay-header-comparator.py` runs that rule at every commit of the pull requests merged in
a window, with the rule declared for the replay and the configuration of each commit, and counts the
records that differed from the scaffold and that a header rule also rejected: the measure of whether
records are still hand-authored. `scripts/time-new-vs-hand.py` times `new` against hand-authoring, in
steps and in seconds, for each record type.

## What's deliberately not built

- **Any header shape other than YAML frontmatter.** The `blockquote` and `bold-list` shapes were
  removed (`MILE-85`), so there is no other shape for `new` to write.
- **Interactive prompting** for `Status`/`Deciders`/etc. — `new` is a one-shot, scriptable command;
  a human or agent edits the placeholder text afterward in whatever tool they're already using.

## References

- ADR-27 — the decision this spec details: what `new` fills in versus leaves as placeholder.
- ADR-3/21 — the stable-ID model `new` assigns from on creation.
- ADR-36 — type-prefixed filenames going forward, legacy names unaffected.
- SPEC-1 — `new`'s original one-line contract this spec fills in the mechanism for.
- SPEC-8 — the identity-resolution tiering `new` reuses from `fix --apply`.
- BUG-3 — the template-priority defect this spec's "configured shape wins unconditionally" rule
  fixes.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-07 | Initial spec. **Why:** MILE-77 found `new` documented only as an ADR while comparable-complexity command areas (`check`, `init`) had specs. | **structural** |
> | 2026-09-08 | Bumped to `0.2`. **Why:** MILE-74 decided `Author` is a required `spec` field, matching the accountability argument already applied to `adr`/`rfc` (MILE-78) -- backfilled with the real handle, not a placeholder. | **substantive** |
> | 2026-09-09 | Added the new required `Subject` field (`MILE-91`): a one-line summary of what this spec covers, readable without opening `Purpose`. | **structural** |
> | 2026-09-11 | §Output's "No other fields" is now false: `notices` (ADR-46) can carry a non-fatal identity-divergence observation. **Why:** this spec's own literal wording would otherwise contradict the shipped output the moment `--by` diverges from an authenticated `gh` login. | **substantive** |
> | 2026-09-11 | Corrected §"The three paths"' identity-resolution order, stale since ADR-31's amendment (`gh api user` wins even over `--by`, which wins over `git config user.name` -- not "`--by` wins outright" as this spec still said). **Why:** caught by review before merge; the same stale order SPEC-8 was already corrected for elsewhere in this same change. | **substantive** |
> | 2026-11-02 | §Display-number assignment now also skips numbers used on other local branches and remote-tracking refs, naming them on stderr, and documents that unfetched refs are invisible (`MILE-89`). Bumped to `0.5`. **Why:** `urzua new` re-assigned numbers already claimed by open PR branches. | **substantive** |
> | 2026-11-02 | Bumped to `0.6`. A title with no slug is refused. **Why:** `new` wrote a slug-less `ADR-N-.md` that its own numbering scan ignored, so the next `new` reissued `N` (`BUG-167`). | **substantive** |
> | 2026-11-04 | Bumped to `0.7`. A type's declared `identity` now decides numbering, the file name's padding and the H1's `PREFIX-N` form; the status field starts at the first declared status value instead of a literal `null`; `Stable-Id` is left out (report `stable_id: null`, warning notice) when a closed `known_fields` does not list it. A pattern `new` cannot name a file for is refused. **Why:** `MILE-151` and `BUG-182` -- the generator and the checker read two grammars, so its output failed `filename.identity-pattern` and `field.quality`. | **substantive** |
> | 2026-11-04 | Bumped to `0.8`. `Stable-Id` is always written and the report's `stable_id` always populated; a closed `known_fields` that omits it yields a warning notice naming the inconsistency instead of an omitted identity. **Why:** `MILE-151` omitted it, contradicting ADR-21 (every record type gets a Stable-Id) and leaving a record with no identity. | **substantive** |
> | 2026-11-04 | Bumped to `0.9`. `new` always synthesizes a YAML frontmatter header and appends a template's body scaffolding when one exists; the "fill the template in" path for a `blockquote` or `bold-list` template is gone. **Why:** `MILE-85` removed those shapes. | **substantive** |
> | 2026-11-04 | Bumped to `0.10`. The H1 id is padded to the file name's width; the header fields a template names that the type declares are kept, blank. **Why:** `BUG-188` -- an unpadded H1 beside a padded file name, and optional template fields dropped. | **substantive** |
> | 2026-11-04 | Bumped to `0.11`. The fields filled with the date and the author are the type's `relation_fields.date` and `relation_fields.author` (default `Date`, `Author`), not literals. **Why:** `MILE-176`. | **substantive** |
> | 2026-11-05 | Bumped to `0.12`. Realized-by names the implementing code and tests, ready for `Shipped` (`MILE-7`). **Why:** the maintainer approved moving this spec to `Shipped`, which requires `Embodiment` and `Realized-by`. | **structural** |
> | 2026-11-05 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-cli/src/commands/new.rs, code:rust/crates/urzua-core/src/new_record.rs, test:rust/crates/urzua-cli/tests/new_integration.rs` -- stated `Not started` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-05 | Bumped to `0.13`. Status changed from Accepted to Shipped. **Why:** Maintainer decision, 2026-11-05: its Realized-by evidence computes Verified and an independent review judged it sound. | **substantive** |
> | 2026-11-05 | Bumped to `0.14`. `urzua new` reports a could-not-run when the highest existing number is the largest a `u32` holds, instead of overflowing and reissuing a number. **Why:** Phase 0 hardening of the core model. | **substantive** |
> | 2026-11-05 | Bumped to `0.15`. `new` creates the type's directory for its first record instead of failing with `could not read`. **Why:** Phase 0 hardening from an adopter switchover -- the first `urzua new waiver` failed. | **substantive** |
> | 2026-11-06 | Bumped to `0.16`. A type that requires `Stable-Id` gets the generated value in that field instead of a blank. **Why:** maintainer decision of 2026-11-05 made `Stable-Id` required on every record type in this repository, and the blank required field overwrote the generated identity. | **substantive** |
> | 2026-11-07 | Bumped to `0.17`. §Display-number assignment documents the opt-in open-pull-request check (`new.check_open_prs`): the fetch of pull-request head refs into `refs/urzua/pr/<segment>/*` with plain git, one namespace per pattern; numbering that skips the numbers held there, including closed and merged pull requests, and in sibling worktrees (untracked files included); the `<git-common-dir>/urzua-new.lock` lock; the offline fallback with a notice and exit 0; and the report's always-present `pull_refs`. Separate clones are stated as the remaining limit. **Why:** `MILE-89` / `ADR-93`. | **substantive** |
> | 2026-11-07 | Bumped to `0.18`. The numbers `new` skipped are reported in a top-level `skipped` list in the JSON, each with its reason (`open-pr <ref>`, `worktree <path>` or `local`), and no longer on stderr; the working-tree-only fallback is a warning notice (`new.numbering`). **Why:** Maintainer decision, 2026-11-07, recorded as an amendment to `ADR-93`: the stderr lines contradicted `ADR-46` decision 8. | **substantive** |
> | 2026-11-07 | Bumped to `0.19`. `new` fills the field a type names under `relation_fields.title` with the record's title and the `revision_log.version_bump` field with `version_bump.initial`; a type declaring neither starts them blank as before. **Why:** `MILE-74` -- `urzua new spec` wrote a blank `Version` and `Subject`, so the record failed `check` before anyone edited it. | **substantive** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/src/commands/new.rs@sha256:5b61c497ff7e, rust/crates/urzua-core/src/new_record.rs@sha256:21f5012c2b5f, rust/crates/urzua-cli/tests/new_integration.rs@sha256:c319a5750aa1 Reason: Pinned the files as they are now after checking each against the record it evidences: declaration.rs and config.yaml still declare pointer_fields and narrative_fields per type (MILE-90), config.yaml still requires Subject on specs with checks.yml gating it (MILE-91), document_model.rs, both section.rs files, schema_version.rs and config.yaml still read the declared identity, fields and sections (MILE-98), .git-hooks/pre-push, the Makefile and checks.yml still run urzua check (MILE-99), waiver.rs, rules/waiver.rs and waiver_stale_integration.rs still implement the waiver type SPEC-10 describes, audit.rs and the own-config and check integration tests still implement SPEC-11, new.rs, new_record.rs and new_integration.rs still implement SPEC-12, explain.rs, both graph.rs files and the own-config test still implement SPEC-13, both migrate.rs files and check_integration.rs still implement SPEC-14, and doctor.rs and its tests still implement SPEC-15. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Bumped to `0.20`. The `code:` and `test:` locators of `Realized-by` are now hash-pinned by `urzua reverify --pin-only` (the `Pinned` row above) and, where the record stated `Drift detected`, its `Embodiment` was recomputed (the tool-authored row above); no behaviour this spec describes changes. **Why:** `MILE-129`, `ADR-97` section 10: a claim is renewed only over pinned code and test evidence, so the corpus is pinned once before expiry is enabled. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 5b61c497ff7e -> 491185f4e11d. Reason: split new::run into lookup_record_type, scan_pull_requests, number_record, build_filename, render_record and write_new_file (new.rs); behaviour unchanged, outputs byte-identical **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 491185f4e11d -> 98d7b5cb1f70. Reason: Read the diff of each re-pinned file against main. cli/commands/new.rs: Notice literals use Notice::new or gain detail: None; no behaviour change. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.22`. The pins this spec's `Realized-by` holds on files this change touched were re-baselined (the `Re-baselined` row above); no behaviour this spec describes changed. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 98d7b5cb1f70 -> 7abffc2519d4. Reason: Read the diff of each pinned file since the old pin and the claim still holds. new.rs: the local git_output helper is gone and the for-each-ref read calls urzua_io::git::stdout_in, which words a failure the same way ('could not run git: ..', 'git <cmd> failed: ..'); nothing else changed; behaviour unchanged, outputs byte-identical. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.23`. The pins this spec's `Realized-by` holds on files this change touched were re-baselined (the `Re-baselined` row above); no behaviour this spec describes changed. | **structural** |
> | 2026-11-09 | Bumped to `0.24`. Re-pin rows in this revision log were reworded to name who re-verified, matching the tool's wording since 2026-11-09; hashes, reasons and dates are unchanged. **Why:** Maintainer decision, 2026-11-09. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` 21f5012c2b5f -> 0f9f2d4f6a94. Reason: Read the diff of each pinned file since the previous pin. rust/crates/urzua-core/src/new_record.rs: parse_record_filename reads the extension through strip_md_extension (any case), with a unit test; nothing else changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.25`. Evidence pins re-baselined for this change; the specification text is unchanged. **Why:** a revision-log entry that adds a structural change bumps `Version`. | **structural** |
> | 2026-11-13 | Bumped to `0.26`. The record scaffold `new` builds moved into `urzua-core` as `scaffold_record`, shared with the coming `waive --from-report`; `new`'s output is unchanged. **Why:** `MILE-205` item 15, the scaffold is shared and not duplicated. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: unspecified): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 7abffc2519d4 -> b465b2c40766, `rust/crates/urzua-core/src/new_record.rs` 0f9f2d4f6a94 -> 258765bfb791. Reason: Read the diff of each pinned file against main. rust/crates/urzua-core/src/new_record.rs: added ScaffoldSpec, scaffold_record and a private declared_template_fields (the header-and-body scaffold moved here from the CLI) plus one unit test; no existing function changed. rust/crates/urzua-cli/src/commands/new.rs: render_record now reads the template file and calls urzua_core::new_record::scaffold_record; its body moved to core unchanged, and new's tests pass unchanged. Nothing else changed in the pinned file, and the output of urzua new is identical. The claim this record evidences still holds. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-13 | Bumped to `0.27`. `ScaffoldSpec` gains optional `Reason` and `Expires` values, caller-supplied header pairs, a first revision-log row and an extra body, for `waive --from-report` (`SPEC-25`); `new` builds it with `ScaffoldSpec::plain` and its output is unchanged. **Why:** `MILE-205`, plan PR3. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` b465b2c40766 -> ade841f31f8d, `rust/crates/urzua-core/src/new_record.rs` 258765bfb791 -> 40f0fce95cd0. Reason: Read the diff of each re-pinned file against main. new.rs: five items (lookup_record_type, Numbered and its three fields, number_record, build_filename, disabled_pull_report) became pub(crate) for waive, and render_record builds the spec with ScaffoldSpec::plain; no behaviour changed and new's tests pass unchanged; new_record.rs: ScaffoldSpec gained optional Reason, Expires, header-pair, log-row and extra-body fields and a ScaffoldSpec::plain constructor; scaffold_record applies them only when set, and render_synthetic_yaml now delegates to a private render_yaml_with with no supplied values, so the output for urzua new is unchanged; added with_first_log_row and three unit tests (identity padding, supplied values, nothing supplied). The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Bumped to `0.28`. `ScaffoldSpec` gains `omit_fields`, header fields left out of the record altogether, used by `waive --from-report --apply` so a draft carries no `Expires` key (`SPEC-25`); `new` passes none and its output is unchanged. **Why:** `MILE-205`, plan PR4. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` ade841f31f8d -> 8cb79491eccb, `rust/crates/urzua-core/src/new_record.rs` 40f0fce95cd0 -> eab8490554bb. Reason: Re-pinned after PR4 of MILE-205 (urzua waive --apply), the stated delta being: new.rs: scan_pull_requests and write_new_file become pub(crate) so waive reuses them; no behaviour change; new_record.rs: ScaffoldSpec gains omit_fields and the YAML renderer drops those fields; new passes none, so its output is unchanged. The claim holds as the changed code does not alter what this record states. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` eab8490554bb -> 4f85670917b9. Reason: Read the diff of each re-pinned file against main and the claim still holds. new_record.rs: one doc comment names PREFIX-999 where it named ADR-999; no code changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Bumped to `0.29`. Evidence pins re-baselined for this change (the `Re-baselined` row above); the specification text is unchanged. **Why:** a revision-log entry that adds a structural change bumps `Version`. | **structural** |
> | 2026-11-14 | Bumped to `0.30`. What `new` prints to stderr for a missing type directory or a missing `extra_dirs` entry is also a `notices` entry (subject `numbering`, info), so stdout carries it. **Why:** the external review's finding 5.4; `ADR-46` item 8. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 8cb79491eccb -> 2254e1c8067c. Reason: Read the diff since the old pin and the claim still holds. new.rs: read_type_filenames takes the notices list and records a missing type directory or extra_dirs entry as an info notice beside the existing stderr line; numbering, template, identity and write logic are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.31`. New section "Comparing a record with the header `new` writes": the opt-in `header.scaffold-mismatch` rule recomputes the header `new` would have written through the unchanged, pure `scaffold_record` and compares an added record with it, and two scripts (`replay-header-comparator.py`, `time-new-vs-hand.py`) measure whether `new` is the path taken and the faster one. `new`'s output is unchanged and carries no provenance stamp. **Why:** `MILE-103`, the maintainer's decision of 2026-11-13: a comparator and a replay, not a stamp. | **structural** |
> | 2026-11-14 | Bumped to `0.32`. The unknown-record-type error points at `record_types:` in the configuration instead of a TOML table. **Why:** the first-run review, finding 6.6 (the `extra_dirs` notice in the JSON is the `0.30` row's). | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 92c75a760cc1 -> 1a5415993507, `rust/crates/urzua-core/src/new_record.rs` 4f85670917b9 -> 203bcd8b4321. Reason: new.rs makes git add -- <path> the report's next action when untracked records are not examined, with a small path helper; new_record.rs dates a template revision-log row whose date cell is YYYY-MM-DD with the day the record is made; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.33`. The pins re-baselined above follow code changed for `MILE-266` and `MILE-267` (printed next actions that run as printed, a revision log in every built-in template); nothing this spec states changes. **Why:** the re-pin rows are structural and `revision-log.version-bump-required` asks for a bump. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` 203bcd8b4321 -> 9ad96b4bc331. Reason: new_record.rs makes the scaffold's reason a (field, value) pair so a declared waiver_fields.reason is written. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.34`. Re-pinned the evidence `MILE-233` changed (the rule vocabulary read from configuration); what this spec states is unchanged. **Why:** a re-pinned versioned spec carries a version above main's. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 1a5415993507 -> 42834880ff2b, `rust/crates/urzua-cli/tests/new_integration.rs` c319a5750aa1 -> 24cdee5f880f. Reason: new.rs refuses to write a record into a path-gated directory through write_new_record, which waive shares; new_integration.rs gains a test that new refuses a path-gated directory; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.35`. Re-pinned the evidence `MILE-288`, `MILE-289` and `MILE-290` changed (the pin attestation rule, path gates on write commands, one definition of blank); what this spec states is unchanged. **Why:** a re-pinned versioned spec carries a version above main's. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 42834880ff2b -> 17c7a9534720. Reason: new.rs refuses a path-gated directory through write_new_record, and a misplaced doc comment moved back to write_new_file; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` 9ad96b4bc331 -> 7e5e07d3aa32. Reason: new_record.rs: the status a scaffold writes is decided by a new public scaffold_status, which scaffold_record calls; it returns the first status value only when the status field is required, which is when the scaffold already wrote it, so every scaffold is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 17c7a9534720 -> 6c20a4215aa2. Reason: new.rs: the header_shape: none refusal moves into scaffold_refusal, which urzua new calls before anything else as before; the message and behaviour are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 6c20a4215aa2 -> ec4ca60b573b. Reason: new.rs: scaffold_refusal also refuses, before numbering, a declared identity pattern that does not compile or reads no PREFIX-N-slug name back, which urzua new refused later before; type_prefix and template_path are shared with explain; the record urzua new writes is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Closing note on this change's re-pins of `rust/crates/urzua-cli/src/commands/new.rs`: in the final file, `scaffold_refusal` holds the two refusals decidable from the configuration alone (`header_shape: none`, and an identity pattern that does not compile), `type_prefix` and `template_path` hold the prefix and template path `urzua new` already used, and the identity-pattern fit stays in `build_filename` after numbering with the real name. `urzua new` and `urzua waive` behave as before this change; an intermediate commit had moved the fit check ahead of numbering, which the earlier row's "the record urzua new writes is unchanged" did not describe. **Why:** review of 2026-11-17 found that intermediate check refused patterns that fit the real number or title. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` ec4ca60b573b -> c8141253b244. Reason: new.rs: scaffold_refusal keeps only the refusals decidable from configuration (header_shape: none, an identity pattern that does not compile); the identity-pattern fit is back in build_filename after numbering with the real name, so urzua new and urzua waive behave as before this change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Bumped to `0.36`. Adds `## A field `new` has no value for`: such a field carries the template's text, the `—` sentinel when required, or is left out, never `null`; the report gains `to_fill` and its next-action reason names those fields; `header.scaffold-mismatch` compares against the null form. Decided by the builder on 2026-11-17, pending maintainer review: the sentinel for a required field with no template text. **Why:** `MILE-322` -- `new` wrote `null`, so a new record started with `field.quality` and `header.pointer-field-clean` findings the author did not cause. | **substantive** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 17c7a9534720 -> db754194da30, `rust/crates/urzua-core/src/new_record.rs` 9ad96b4bc331 -> 048a39513924, `rust/crates/urzua-cli/tests/new_integration.rs` 24cdee5f880f -> eafc3593c1d4. Reason: new.rs takes the fields to fill from the scaffold and puts them in the report as to_fill; numbering, naming, identity and writing are unchanged; new_integration.rs: two assertions that pinned a null field now expect the template's text and the em-dash sentinel; new_record.rs writes a field new has no value for as the template's text, the em-dash sentinel when required, or leaves it out, never null, and returns the fields still to fill through scaffold_record_reporting; ScaffoldSpec gains unset_as_null for the comparison scaffold; the tests that pinned null now assert the new forms. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Bumped to `0.37`. Replaces the design described in the `0.36` rows (template text, the `—` sentinel or omission) with the empty-value design. Rewrites `## A field `new` has no value for`: such a field is written empty, required or optional, never as the template's text, the `—` sentinel or `null`, and the field set is unchanged; `to_fill` entries are `{field, required, hint}` with the template's text as `hint`; an empty required field keeps `field.quality`'s Blank finding and an empty optional field draws none; `header.scaffold-mismatch` compares against the empty form. **Why:** maintainer decision of 2026-11-17 on `MILE-322` ("leave it empty and tell the agent what to fill"), after review found template prose landing in pointer, date and grouping fields under `0.36`. | **substantive** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` 048a39513924 -> 79c4d91d065f, `rust/crates/urzua-cli/tests/new_integration.rs` eafc3593c1d4 -> e25c6bfd1efb. Reason: new_integration.rs: two assertions now expect the empty form (Deciders:, Gist:) instead of template text and the em-dash sentinel; new_record.rs writes a field new has no value for empty (Field:), never the template's text, the em-dash sentinel or null, keeps the same field set, and returns to_fill entries {field, required, hint} with the template's text as hint; the unset_as_null comparison flag is removed since an empty field reads as null; its unit tests assert the empty form. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Bumped to `0.38`. States that a present but empty `Expires` on a suppression record leaves it without effect and is reported, as on release 0.4.7, and that an empty optional field is silent only where silence cannot widen what is allowed. **Why:** review of `MILE-322`'s pull request found that reading an empty `Expires` as absent made a waiver permanent. | **substantive** |
> | 2026-11-17 | Bumped to `0.39`. `to_fill` entries carry `allowed`, the type's declared `field_values` for the field, and `hint` gives that list in `field.quality`'s `allowed:` form when it exists; a `—` template value is no hint; the status field starts at `statuses.initial` when declared, not the first of `statuses.values`; the empty required field's finding is quoted in the wording main adopted ("is empty"). **Why:** merging main, whose `field.quality` names declared values (`MILE-327`), into `MILE-322`'s pull request, so the hint and the finding agree. | **substantive** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` 79c4d91d065f -> 5909f7fd05b3. Reason: new_record.rs starts a record at statuses.initial when declared (BUG-199), adds `allowed` (the type's field_values) to each to_fill entry and words the hint as that list when declared, offers no em-dash template value as a hint, with unit tests for each. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Bumped to `0.40`. The report gains `status_from`, naming where the starting status came from and the other declared initial states. **Why:** `BUG-199` -- the maintainer asked for the initial-state defect to be fixed in this pull request (2026-11-17), and an agent should see when the choice among several initial states was made for it. | **substantive** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` db754194da30 -> 130b8b1d8bbd, `rust/crates/urzua-core/src/new_record.rs` 5909f7fd05b3 -> 08fe0a8a09c6. Reason: new.rs puts status_from into new's report; numbering, naming, identity and writing are unchanged; new_record.rs adds StatusFrom and status_from(), which picks the first of statuses.initial (else the first of statuses.values) and lists the other initial states; the scaffold takes its starting status from it. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | The rows of 2026-11-17 (`0.36`), 2026-11-17 (`0.37`), 2026-11-17 (re-baseline) describe intermediate states of the pull request for `MILE-322` and `MILE-324` that the final change does not contain: a `ScaffoldSpec.unset_as_null` flag; writing a field `new` has no value for as the template's text, the `—` sentinel or nothing. The final change writes such a field empty and lists it in `to_fill`, has no such flag or function, leaves `is_record_reference`'s visibility as on main, and keeps a present but empty `Expires` expired, as releases 0.4.7 and 0.4.8 do. The earlier rows stay as history. **Why:** review of that pull request asked that rows naming designs absent from the final tree be closed. | **structural** |
> | 2026-11-17 | Bumped to `0.41`. Gives the maintainer's acceptance its own sentence, covering only "leave it empty and tell the agent what to fill", and marks the rest of the section decided by the builder, pending maintainer review; date, author and status fill only a required field; `to_fill` gains `if_empty`, and a hint is never a dash or a built-in placeholder word; the next action separates required from optional fields; a required pointer left empty is still reported. **Why:** review of the pull request for `MILE-322` and `MILE-324`: the acceptance sat beside decisions the maintainer had not seen, template-only fields were filled where release 0.4.8 left them for the author, and the next action named optional fields as if required. | **substantive** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 130b8b1d8bbd -> c71281cac1bd, `rust/crates/urzua-core/src/new_record.rs` 08fe0a8a09c6 -> 3fcf76bf181b. Reason: new.rs moves the staging decision into needs_staging so run stays within the function-length bound; behaviour is unchanged; new_record.rs fills date, author and status only in a field the type requires (a template-only field is written empty), adds if_empty to to_fill entries for a suppression type's Expires and permanent fields, offers no dash or built-in placeholder word as a hint, and rewords its comments without record ids; unit tests cover each. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Bumped to `0.42`. Merges main's `urzua explain --types` rows; the starting-status choice (`statuses.initial`, else the first of `statuses.values`, only for a required status field) lives in `new_record::scaffold_status`, which `explain`'s `new_writes` and `new`'s `status_from` share. **Why:** merging main, where `explain` (`#579`) moved the choice into that shared function. | **substantive** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` c8141253b244 -> bbe0a325237d, `rust/crates/urzua-core/src/new_record.rs` 7e5e07d3aa32 -> e0fddc5bea48. Reason: new.rs: render_record keeps returning to_fill and reads the template through main's template_path helper; it also carries main's merged `urzua explain --types` changes (#579), which main's own review covered; new_record.rs: scaffold_status now delegates to status_from, which holds the one starting-status choice (statuses.initial, else the first value, only for a required status field) shared by the scaffold, new's status_from and explain's new_writes; it also carries main's merged `urzua explain --types` changes (#579), which main's own review covered. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` e0fddc5bea48 -> 7f1278fc462c. Reason: new_record.rs: scaffold_status delegates to status_from (its required-field gate uses contains), which holds the one starting-status choice (statuses.initial, else the first value, only for a required status field) shared by the scaffold, new's status_from and explain's new_writes; it also carries main's merged `urzua explain --types` changes (#579), which main's own review covered. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` bbe0a325237d -> cbebcb6a24e3. Reason: new.rs: the template read in render_record moved into a pub(crate) read_template(repo_root, record_type) that render_record calls and explain --types also calls; it is the same urzua_io::read_to_string(...).ok() on the same path, so urzua new reads and scaffolds as before, and the use std::path import gains Path. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` cbebcb6a24e3 -> e8fc6411e102. Reason: Read the diff of rust/crates/urzua-cli/src/commands/new.rs against main. rust/crates/urzua-cli/src/commands/new.rs: its could-not-run emitters name FailureKind::Environment; nothing else changed. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` e8fc6411e102 -> a8e64fc81624. Reason: Read the diff of rust/crates/urzua-cli/src/commands/new.rs against main. rust/crates/urzua-cli/src/commands/new.rs: Failure now carries a non-optional kind and has no conversion from a bare message, so a refusal states its kind where it is made; an unrecognized record type, a title with no slug and an unresolvable identity are usage. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` a8e64fc81624 -> dca4aeb867a9. Reason: Read the diff of rust/crates/urzua-cli/src/commands/new.rs against main. rust/crates/urzua-cli/src/commands/new.rs: Failure now carries a non-optional kind and has no conversion from a bare message, so a refusal states its kind where it is made; an unrecognized record type, a title with no slug and an unresolvable identity are usage. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Bumped to `0.43`. `--in <folder>` chooses the folder a record is written into, and numbering reads the nested folders of a type declared `recursive`. **Why:** `MILE-254`. | **substantive** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` dca4aeb867a9 -> 2dffc5923c66. Reason: Read the diff of each pinned file. new.rs: adds `--in <folder>` (target_dir accepts a folder the type owns, else a usage error before numbering or writing); numbering reads a recursive type's nested folders in the working tree, other refs and sibling worktrees; assign_display_number takes the type config instead of its directory list. Non-recursive numbering is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 2dffc5923c66 -> 3e7ecf2fa336. Reason: Read the diff of each pinned file. new.rs: numbering reads every entry name again (entry_names), whatever its kind, so in a type without `recursive` a folder or link named like a record reserves its number as before #720; for a recursive type it also reads the names in real folders beneath. This corrects this PR's earlier re-pin reason 'Non-recursive numbering is unchanged', which was false: that version read only regular files. `--in` is refused when any component of the folder is a symbolic link. run() was split (type_and_folder, resolve_author) to stay within the function-length bound; behaviour unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Bumped to `0.44`. `new` writes its notices to the report only: the copies it printed on stderr (a type directory or `extra_dirs` entry that does not exist, a failed pull-ref fetch) are removed. **Why:** `MILE-366`, the published agent CLI contract 1.1 (RFC-4 section 2): a command printing a report writes nothing on stderr. | **substantive** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 3e7ecf2fa336 -> 8cd906c23e2a. Reason: new.rs: the three eprintln! copies of notices (a missing type directory or extra_dirs entry, a failed pull-ref fetch) are removed; each notice is still pushed to the report's notices, and numbering is unchanged (MILE-366) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Bumped to `0.45`. `--name` and a title-derived name for a type declaring `identity: {from: name}`: no number, the name and whether it was given or derived in the report, a taken name refused with a `--name` next action and never suffixed. **Why:** `MILE-380`, `ADR-112` point 6. | **substantive** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 8cd906c23e2a -> 050d28e49d39, `rust/crates/urzua-core/src/new_record.rs` 7f1278fc462c -> 2a04e62b33ab. Reason: Read the diff of each pinned file. new.rs: run dispatches to run_numbered (the former body, unchanged apart from borrowing) or run_named for a type declaring identity {from: name}, which takes --name or a title-derived name, assigns no number and refuses a taken name; --name on a numbered type is refused; display_number is reported as before; new_record.rs: NewRecordParams gains h1_name_id, false in every existing case and set only for a name-id type, whose H1 is the title alone; tests set the field; numbered rendering is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 050d28e49d39 -> 4069a8ce22f2. Reason: new.rs: writes <dir>/<name>/<entry> for a folder type and numbers past folder names, including on other refs **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 4069a8ce22f2 -> 4acedeb54de0. Reason: MILE-234 read the diff of each pinned file: new.rs: passes new.stale_lock_seconds to acquire_lock, nothing else changed. The pinned claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Bumped to `0.46`. A template header line listing single-token options drafts its first option in any field; the status field and the other fields `new` does not decide never take one, a declared vocabulary must list the option, and the report and `explain --types` list option defaults, which no scaffold comparison holds the author to. Pins re-baselined for this change. **Why:** decision ref 4049, the maintainer's choice of option c: `urzua new` takes the first listed value for any field whose template line lists options, so a repository's own default (a milestone's `Priority: P2`) lives in its template and a fresh draft passes `schedule.require_priority`. | **substantive** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` 2a04e62b33ab -> 375c5a69e458. Reason: Read the diff of each pinned file. new_record.rs: added first_option and UnsetFields::first_option, and render_yaml_with writes a template line's first single-token option for a field new has no other value for; the status field still starts at the declared initial status, and two unit tests changed their template text so it is no longer an options list. milestone.md template: one added line, Priority with options P2 P0 P1 P3. SPEC-12 describes the first-option rule at Version 0.46. The claims these records evidence still hold. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 4acedeb54de0 -> e67d59986c78, `rust/crates/urzua-core/src/new_record.rs` 375c5a69e458 -> 7742fe2c286f. Reason: Read the diff of each pinned file. new_record.rs: option defaults skip the status field and fields a relation role or a status require or forbid rule names, take the first option only when the declared vocabulary lists it, and treat a placeholder part as no list; scaffold_record_detailed and ScaffoldSpec.option_defaults let header.scaffold-mismatch compare without them. new.rs and report.rs: the new report lists option_defaults. record.rs: harness record new empties the option-default fields in the scaffold snapshot so finish lets the author change them. field_state.rs: is_template_placeholder added, nothing else changed. explain_types.rs: the type template lists option_defaults. The claims these records evidence still hold. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` 7742fe2c286f -> 91b9e8756b79. Reason: Read the diff of each pinned file. new_record.rs: first_option refuses a whole value wrapped in angle brackets or backticks; is_decided_field now reads the status the record starts at, so a require rule that includes it no longer decides the field; the unit tests are unchanged. field_state.rs: is_template_placeholder reads the type's vocabularies through vocabularies_of, so declared pending words count. SPEC-12 and SPEC-13 document these rules and option_defaults. The claims these records evidence still hold. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/new_record.rs` 91b9e8756b79 -> c3897c3a95cb. Reason: Read the diff of the pinned file. new_record.rs: at_entry in is_decided_field now treats a status rule with an empty when as applying at every status, the starting one included, for require and forbid alike; nothing else changed. SPEC-12 is unchanged in meaning. The claims these records evidence still hold. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Bumped to `0.47`. States that a `statuses.require` or `statuses.forbid` rule with no `when` applies at every status, so a field it names is not given an option default; the code already did this. **Why:** the spec named only a `forbid` rule whose `when` names the starting status. | **substantive** |
> | 2026-12-16 | Bumped to `0.48`. Corrected the 0.47 row above, which said a `statuses.require` rule with no `when` withholds the option default: only a `statuses.forbid` rule with no `when` does; a `statuses.require` rule with no `when` covers the starting status, so its field keeps the default, as the clause added in 0.47 already says. **Why:** caught by review before merge; the code (`at_entry` in `is_decided_field`) and the test `a_field_required_by_a_when_field_rule_alone_keeps_its_default` keep the default. | **structural** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` e67d59986c78 -> a267146fea0c. Reason: new.rs takes its printed placeholder from the shared list; output unchanged (BUG-307, BUG-308, BUG-309) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` a267146fea0c -> f33bbc3e5237. Reason: commands/new.rs: the record is written through the shared check, which judges the path gate on the file written; numbering, naming and the record's text are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
