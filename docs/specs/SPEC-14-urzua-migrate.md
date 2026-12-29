---
Stable-Id: 01M6R3NK5EEDKBJSNGJHTYE0QZ
Version: '0.32'
Date: 2026-09-07
Status: Shipped
Embodiment: Verified
Realized-by: code:rust/crates/urzua-cli/src/commands/migrate.rs@sha256:b5e15874b01663dbca151375b624986868f40e21296a8a3d04028038ea8ab91b, code:rust/crates/urzua-core/src/migrate.rs@sha256:ac9fa74246432e761c9fc6e84c4863cf5e5021f0ae38cea8240ee3e934098058, test:rust/crates/urzua-core/src/migrate.rs@sha256:ac9fa74246432e761c9fc6e84c4863cf5e5021f0ae38cea8240ee3e934098058, test:rust/crates/urzua-cli/tests/check_integration.rs@sha256:22db17be93b7962cbacd9f8e3e7bf2b3d723cc5551598d0629a46e1bce8a711d, code:rust/crates/urzua-cli/src/commands/migrate_filenames.rs@sha256:42aabd20b069f8508fcadc10cdfcf834532201592df0d045dc3c762f80238a96, code:rust/crates/urzua-core/src/migrate_filenames.rs@sha256:654d7f18c094608c4a23efd9ab64a00264fcfffe309757093022c44fb8e28a4e, test:rust/crates/urzua-core/src/migrate_filenames.rs@sha256:654d7f18c094608c4a23efd9ab64a00264fcfffe309757093022c44fb8e28a4e, test:rust/crates/urzua-cli/tests/migrate_filenames_integration.rs@sha256:01268b37e162301893b268033444a65ffcf051cf47391ccc7a7fec358a98bed5
Author: beauwilliams
Subject: '`urzua migrate ids`/`urzua migrate filenames`/`urzua migrate schema`/`urzua migrate config` -- backfilling stable IDs, renaming record files to the declared filename convention, previewing schema changes and rewriting a config to the current schema version.'
Implements: ADR-21, ADR-22, ADR-77
Parent: SPEC-1
---
# SPEC-14 — `urzua migrate`

## Purpose

Migrates the corpus itself — four genuinely different operations under one verb, not one command
with mode flags: backfilling stable identifiers onto existing records, renaming record files to
the filename convention their type declares, previewing what a
newly-required field would break before it's ever added to config, and rewriting the config from the
previous schema version to the current one.

## `urzua migrate ids`

Backfills a `Stable-Id` header field (ULID, ADR-21) into every record lacking one, retaining the
filename's current number as the display number unchanged — cross-references keep resolving by
filename-derived number exactly as they do today; nothing about `pointer.resolution` changes.
Dry-run by default; `--apply` writes.

**Encoding**: ULID — 128-bit, time-ordered, lexicographically sortable, collision-free without
coordination (the property concurrent agent branches need). Backfilled IDs are stamped with the
migration run's own time, not each record's original git history — ADR-3 §6's proposal to derive
backfill timestamps from git history is a named, tracked simplification, not silently dropped,
since nothing in the schema currently reads or sorts by a stable ID's embedded timestamp.

`urzua-id::StableId::generate()` wraps `ulid::Ulid::generate()`.

**Output (shipped, ADR-46)**:

```json
{
  "status": "ok",
  "apply": true,
  "missing": ["docs/adr/0001-x.md"],
  "written": 1,
  "results": [
    { "record": "docs/adr/0001-x.md", "outcome": "applied" }
  ]
}
```

`results` is present only on `--apply` (a dry run has nothing to report per-file beyond `missing`
itself). Each result's `outcome` is `applied`, `skipped` (no header-shaped region found -- carries an
`error` message), or `failed` (the write itself failed -- also carries an `error` message). Exit code
is 1 if any result is `failed`, 0 otherwise -- `skipped` does not affect it, since it isn't a write
failure. `status` is `partial-failure` (not `ok`) when any result is `failed`, so the report and the exit
code agree. `--apply` takes the lock `fix --apply` takes (`.urzua/cache/fix.lock`), re-reads each record
right before writing and fails that record, writing nothing, if it changed since it was read, and
replaces each file through a temporary file and a rename, so it cannot overwrite a concurrent edit or
leave a truncated record. A record whose header would not read back with the new line (a flow mapping, for one), and
one that still has conflict markers, is `failed` and left as it is (`SPEC-8`). `migrate config` replaces the config the same way.

`written` counts the records `--apply` wrote (`0` on a dry run), so a run that wrote nothing reads as one
(`SPEC-1`, no silent no-op). A record of a type declaring `header_shape: none` has no header to hold a
`Stable-Id`: its result is `skipped` with an `error` naming the type and `header_shape: none`, and a
`migrate-ids` warning notice counts such records and names their types, on a dry run (`--apply` writes
nothing to them) and on `--apply` (nothing was written to them). Decided by the builder on 2026-11-16,
pending maintainer review (`MILE-265`). When `--apply` had records to write and every one belongs to such a type, the
status is `not-run` and the exit code 2, so a run that wrote nothing does not read as success; `written`
stays `0` with the reason.

## `urzua migrate filenames`

Renames every record file whose name does not match its type's filename convention, and rewrites the
citations of the renamed paths (`MILE-134`; `RFC-46` was rejected, so a corpus in another shape is
renamed rather than tolerated, `ADR-36`). Dry-run by default; `--apply` writes, as `migrate ids` does. A file with conflict markers among those it would
rewrite or rename fails the run with nothing written.

- **What the report says it looked at.** `population` (`unit: record`, `eligible`, `examined`, ...) counts the records the plan read, so a run that renames nothing, or skips every record, is told apart from a run over no records.
- **Which files.** The records `filename.identity-pattern` reports: a file directly in a type's `dir`
  whose name yields no record id. A file already on the convention is never touched.
- **The new name** is read from the type's declared `identity.pattern`, never a hardcoded shape. The
  leading digits of the old name are the number, the rest (after any `-`, `_` or space) is the slug, and
  the name is `PREFIX-NUMBER-slug.md`, the number keeping its written zero-padding when the pattern
  accepts it, otherwise widened or narrowed to the nearest width it accepts, never changing the number's
  value (`5-x.md` becomes `ADR-0005-x.md` and `00012-z.md` becomes `ADR-0012-z.md` under `\d{4}`). A name
  that already carries the prefix but is mispadded for the pattern (`ADR-5-x.md`) keeps its number. A type declaring no pattern gets `TYPE-NNNN-slug.md` as written. The directory, number and
  slug never change, so the record id is the same and the file is untouched apart from its citations.
  `Stable-Id` is not read or written, so a rename keeps the pairing the decider gate uses (`ADR-89`); a
  record without one is named in a `stable-id-missing` notice, because a diff can pair the rename
  with the old file only through it, and `migrate ids --apply` should run first.
- **Citations.** Every path token ending `.md` in a record or any other tracked markdown file is read
  as the file's own relative link (`../adr/x.md`, `x.md`), a `./` path, which is read as the file's own relative link and then as a repository path (`./docs/adr/x.md` from a file in another directory), a repository path (`docs/adr/x.md`)
  or a root path (`/docs/adr/x.md`); one that leads to a renamed file has its file name replaced and
  nothing else (a `#anchor`, the directory part and the surrounding text stay). A same-named file in
  another directory is not a citation. A citation in a tracked file that is not markdown (code,
  configuration, text) is not edited: it is reported in `unrewritten`. A tracked file the run does not read is
  neither rewritten nor listed under `unrewritten`, so each is listed in `unscanned` (`file`, `size` when the file is
  a regular file, `reason`) with an `unscanned` warning notice; with `--apply` the notice says the renamed records may
  still be cited from those files. The `reason` is `over-limit` (larger than `migrate.max_scanned_bytes`, default
  2 MiB; configurable, see `SPEC-3`), `unreadable` (the file cannot be opened or read), `not-utf8` (its bytes are not
  UTF-8 text) or `not-a-file` (a symlink or another entry that is not a regular file). A tracked path that is no
  longer on disk is not listed, since there is nothing to read. The notice names the first five files and how many
  more there are; `unscanned` lists all of them. The `max_scanned_bytes` bound is not a security floor: it only
  limits which files a command a person runs searches, and what it skips is reported.
- **Skipped, never overwritten.** A file with no leading number, a number too large to read, a name the
  declared pattern rejects, a new name that is already a file or another rename's new name, and a
  number that is already another record's of the type or that two renames would both take (`5-x.md` and
  `0005-y.md`: one record id on two files) are listed in `skipped` with a `reason` (`no-number`,
  `number-too-large`, `pattern-rejects`, `target-exists`, `number-collision`) and left alone. A
  collision skips every file of the clash, since renaming one would hide it. A folder record
  (`layout: folder`, `ADR-111`) is skipped with `folder-record`: its id is read from the folder name,
  and renaming its entry file would unmake it. Nothing is overwritten.
- **Evidence pins.** A pin (`path@sha256:...`) on a file whose text the run rewrites goes stale. The
  command never re-pins, because a re-pin carries a reason a person attests: each such pin is listed in
  `stale_pins` (`file`, `line`, `locator`, `changed_file`) with a `stale-pins` notice, and `urzua fix
  --rebaseline` re-pins them.
- **Writes.** `--apply` takes the `fix` lock, rewrites citations first (each file re-read and replaced
  atomically, failing without writing if it changed since it was read), then renames; a failed rewrite
  stops the renames, so a renamed file never keeps citations of its old name. It uses the filesystem, not
  `git mv`: git sees a delete and an add that its rename detection pairs, and nothing is staged. A second
  applied run finds nothing to rename, reports empty lists and writes nothing.
- **A failed rename.** If a rename fails after the rewrites, the rewritten citations name the new path
  of a file still at its old one: the rename is reported `failed` (exit 1, `partial-failure`) and the
  rewrites stay. Running the command again heals it: the file is still off the convention, so it is
  renamed, and its citations already read the new name.

```json
{
  "status": "ok",
  "apply": true,
  "renames": [
    { "record_type": "adr", "from": "docs/adr/0001-first.md", "to": "docs/adr/ADR-0001-first.md" }
  ],
  "rewrites": [
    { "file": "docs/adr/ADR-0002-second.md", "line": 9, "from": "./0001-first.md", "to": "./ADR-0001-first.md" }
  ],
  "stale_pins": [],
  "unrewritten": [
    { "file": "notes.txt", "line": 1, "reference": "docs/adr/0001-first.md", "renamed_to": "docs/adr/ADR-0001-first.md" }
  ],
  "skipped": [
    { "from": "docs/adr/README.md", "reason": "no-number", "message": "..." }
  ],
  "unscanned": [
    { "file": "docs/export.md", "size": 3145728, "reason": "over-limit" },
    { "file": "docs/legacy.txt", "size": 412, "reason": "not-utf8" }
  ],
  "results": [
    { "path": "docs/adr/ADR-0002-second.md", "action": "rewrite", "outcome": "applied" },
    { "path": "docs/adr/0001-first.md", "action": "rename", "outcome": "applied" }
  ]
}
```

`results` is present only when something was written; each `outcome` is `applied`, `failed` (carries an
`error`) or `skipped` (a rename stopped by a failed rewrite). Exit code is 1 if any result is `failed`,
and `status` is then `partial-failure`.

## `urzua migrate schema --report --field <Name>`

The only implemented tier of a three-tier design (report, waiver-assist, apply). Lists every record
lacking a real value for `Name` — using the same blank/placeholder/pending/present classification
`field.quality` already applies to declared required fields, against a field that isn't declared
yet — without touching config or any record. Read-only, same as `check`. Errors with exactly what's
missing if invoked without both `--report` and `--field <Name>`, rather than doing nothing silently.

## `urzua migrate config`

Rewrites `.urzua/config.yaml` (or the file `--config` names) from the previous schema version `N-1` to
the current `N`, in place (`ADR-77`; the window, the version-1 upgrade and the bump rule are in
`SPEC-3`'s "Supported schema versions"). It edits lines rather than re-serializing, so comments and
layout survive, then checks that the edited text loads exactly as the in-memory upgrade `check` performs
would have, and writes nothing otherwise: a file the upgrade cannot make valid (a removed
`header_shape`, say) is left exactly as it was and the command exits 2 with the reason.

- **No flags.** There is no dry run: `check` already shows what an `N-1` config would become, as one
  warning, and the rewrite is a plain file edit under version control.
- **A config at `N`** is left alone: `outcome: "nothing-to-do"`, `changes: []`, exit 0. A second run
  after a rewrite is exactly this.
- **A config outside `N-1` and `N`** is never read further. It is a could-not-run (exit 2) carrying the
  same `schema_version_error` object `check` gives, whose `migration` names the release to install and
  the command to run with it.

```json
{
  "status": "ok",
  "file": ".urzua/config.yaml",
  "outcome": "migrated",
  "from": 1,
  "to": 2,
  "changes": [
    { "action": "dropped", "key": "record_types.adr.header_layout", "reason": "no rule reads it any more; ..." },
    { "action": "added", "key": "rules.field.quality", "value": "error", "reason": "a version-1 build ran this rule at this severity; ..." }
  ]
}
```

`outcome` is `migrated` or `nothing-to-do`. Each change is one key: `action` is `added`, `changed`,
`renamed`, `moved` or `dropped`; `key` is a dotted path from the top of the file; `to` names the new
path of a rename or a move; `value` is what an added or changed key now holds; `reason` says why.

## What's deliberately not built

- **`migrate schema --assist-waivers`** — generating a draft waiver (placeholder `Reason`, human
  edits before commit) for every record a newly-required field would break. Blocked on deciding
  whether a generated draft preserves the review property RFC-11's waiver model depends on, or
  whether only a human-authored waiver (SPEC-10) does.
- **`migrate schema --apply`** — delegating to `urzua fix` (SPEC-8) for whichever fields happen to
  be tool-writable. Structurally, almost none are: most newly-required fields (e.g. `Reviewers`)
  need human authorship, the same eligibility question SPEC-8 already answers for `Embodiment`.
  `fix`'s own apply mode existing (SPEC-8) makes this delegation technically possible now, but the
  eligibility question — which fields, if any, would ever qualify — is still open.

## References

- ADR-21 — the ULID encoding decision and its named git-history-timestamp simplification.
- ADR-22 — report-mode-only, and why the other two tiers aren't built yet.
- ADR-77, RFC-49 — the support window and the migration path `migrate config` is.
- ADR-3 — the stable-identity/display-number separation `migrate ids` backfills onto existing
  records.
- SPEC-8 — `fix`'s eligibility test, which `migrate schema --apply` would need to delegate to.
- SPEC-10 — the waiver record shape `--assist-waivers` would need to respect.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-07 | Initial spec, bundling `migrate ids` and `migrate schema` since SPEC-1 already treats them as one feature area under one verb. **Why:** MILE-77 found `migrate` documented only as two separate ADRs while comparable-complexity command areas (`check`, `init`) had specs. | **structural** |
> | 2026-09-08 | Bumped to `0.2`. **Why:** MILE-74 decided `Author` is a required `spec` field, matching the accountability argument already applied to `adr`/`rfc` (MILE-78) -- backfilled with the real handle, not a placeholder. | **substantive** |
> | 2026-09-09 | Added the new required `Subject` field (`MILE-91`): a one-line summary of what this spec covers, readable without opening `Purpose`. | **structural** |
> | 2026-09-11 | Added `migrate ids`'s output contract (`missing`/`results`, BUG-20, ADR-46) -- previously undocumented, since the command printed plain-text prose rather than JSON. `--apply` now also exits 1 on a real write failure, matching `fix --apply`'s own signal for the same shape of outcome. | **substantive** |
> | 2026-11-05 | Bumped to `0.5`. Added `Realized-by` naming the implementing code and the tests that exercise this spec: the `migrate` unit tests in `urzua-core/src/migrate.rs` and the `migrate_ids_*` tests in `check_integration.rs`. **Why:** the maintainer approved moving this spec to `Shipped`, which requires `Embodiment` and `Realized-by`; the tests run this repository's own `.urzua/config.yaml`. | **structural** |
> | 2026-11-05 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-cli/src/commands/migrate.rs, code:rust/crates/urzua-core/src/migrate.rs, test:rust/crates/urzua-core/src/migrate.rs, test:rust/crates/urzua-cli/tests/check_integration.rs` -- stated `Not started` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-05 | Status changed from Accepted to Shipped and bumped to `0.6`. **Why:** maintainer decision of 2026-11-05 to ship the specs whose implementation is verified; `Embodiment: Verified` with `Realized-by` naming the implementing code and tests. | **structural** |
> | 2026-11-05 | Bumped to `0.7`. Added `urzua migrate config` and its output contract. **Why:** `ADR-77` / `MILE-34` -- a config on the previous schema version needs a command that rewrites it. | **substantive** |
> | 2026-11-05 | Bumped to `0.8`. `migrate schema --report` classifies the candidate field with the same classifier `field.quality` uses, including a type's `template_placeholders` vocabulary and declared `pending` values, and reads `.urzua/templates/` to do so. **Why:** Phase 0 hardening of the core model: the preview disagreed with the rule for template-vocabulary types. | **substantive** |
> | 2026-11-05 | Bumped to `0.9`. `migrate ids --apply` reports `status: partial-failure` when a write failed, takes the `fix` lock, re-reads before writing, and writes atomically; `migrate config` writes atomically. **Why:** review of the CLI found `status: ok` printed beside exit 1, and a write from the text read at session start with no lock overwriting a record edited in between. | **substantive** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 4 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/src/commands/migrate.rs@sha256:772ecad047bc, rust/crates/urzua-core/src/migrate.rs@sha256:58ae3634352f, rust/crates/urzua-core/src/migrate.rs@sha256:58ae3634352f, rust/crates/urzua-cli/tests/check_integration.rs@sha256:f893cb99b833 Reason: Pinned the files as they are now after checking each against the record it evidences: declaration.rs and config.yaml still declare pointer_fields and narrative_fields per type (MILE-90), config.yaml still requires Subject on specs with checks.yml gating it (MILE-91), document_model.rs, both section.rs files, schema_version.rs and config.yaml still read the declared identity, fields and sections (MILE-98), .git-hooks/pre-push, the Makefile and checks.yml still run urzua check (MILE-99), waiver.rs, rules/waiver.rs and waiver_stale_integration.rs still implement the waiver type SPEC-10 describes, audit.rs and the own-config and check integration tests still implement SPEC-11, new.rs, new_record.rs and new_integration.rs still implement SPEC-12, explain.rs, both graph.rs files and the own-config test still implement SPEC-13, both migrate.rs files and check_integration.rs still implement SPEC-14, and doctor.rs and its tests still implement SPEC-15. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Bumped to `0.10`. The `code:` and `test:` locators of `Realized-by` are now hash-pinned by `urzua reverify --pin-only` (the `Pinned` row above) and, where the record stated `Drift detected`, its `Embodiment` was recomputed (the tool-authored row above); no behaviour this spec describes changes. **Why:** `MILE-129`, `ADR-97` section 10: a claim is renewed only over pinned code and test evidence, so the corpus is pinned once before expiry is enabled. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` f893cb99b833 -> 8538aedb7492. Reason: the tests in check_integration.rs now name real tracked files; the behaviour this record relies on is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.11`. The `Realized-by` pin on `check_integration.rs` was re-baselined (the `Re-baselined` row above) after its tests were changed to name real tracked files; no behaviour this spec describes changes. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 8538aedb7492 -> 5ab61b95fd58. Reason: check_integration.rs: the only change is in pre_commit_hook_stops_a_planted_bad_header_with_the_real_binary, which now symlinks the urzua binary into the fixture instead of copying it (a copy raced a forking test thread and failed with ETXTBSY under load); the test's setup, planted defect and assertions are otherwise unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 772ecad047bc -> f3fe484ef1e8. Reason: split run_ids_inner, moving per-record work into backfill_stable_id (migrate.rs); behaviour unchanged, outputs byte-identical **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 58ae3634352f -> a8b30583f965. Reason: Read the diff of each re-pinned file against main. core/migrate.rs: the Notice literal gains detail: None; no behaviour change. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.14`. The pins this spec's `Realized-by` holds on files this change touched were re-baselined (the `Re-baselined` row above); no behaviour this spec describes changed. | **structural** |
> | 2026-11-09 | Bumped to `0.15`. Re-pin rows in this revision log were reworded to name who re-verified, matching the tool's wording since 2026-11-09; hashes, reasons and dates are unchanged. **Why:** Maintainer decision, 2026-11-09. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 5ab61b95fd58 -> a60c9c61b94c. Reason: Read the diff of each pinned file since the previous pin. rust/crates/urzua-cli/tests/check_integration.rs: adds one regression test that a claim file with an upper-case .MD extension under claim_paths is read; nothing else changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.16`. Evidence pins re-baselined for this change; the specification text is unchanged. **Why:** a revision-log entry that adds a structural change bumps `Version`. | **structural** |
> | 2026-11-13 | Bumped to `0.17`. Added `urzua migrate filenames` and its output contract. **Why:** `MILE-134`: a corpus whose record files are named in another shape is renamed to the type's declared convention, with its citations rewritten, rather than by a one-off script. | **substantive** |
> | 2026-11-13 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 4 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/src/commands/migrate_filenames.rs@sha256:39efa2e76028, rust/crates/urzua-core/src/migrate_filenames.rs@sha256:fc13122703fe, rust/crates/urzua-core/src/migrate_filenames.rs@sha256:fc13122703fe, rust/crates/urzua-cli/tests/migrate_filenames_integration.rs@sha256:fc77b1cc5faf Reason: Pinned the new migrate filenames code and tests this record evidences, as written in this change **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-13 | Bumped to `0.18`. `migrate filenames` skips a record-id clash (`number-collision`), narrows zero-padding as well as widening it, fixes a prefixed but mispadded name, lists the evidence pins its rewrites make stale (`stale_pins`) instead of re-pinning them, and states what a failed rename leaves and that a rerun heals it. **Why:** review of the first build of `MILE-134`. | **substantive** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` 39efa2e76028 -> f5b90c25b3a3, `rust/crates/urzua-core/src/migrate_filenames.rs` fc13122703fe -> a7126c7f473c, `rust/crates/urzua-cli/tests/migrate_filenames_integration.rs` fc77b1cc5faf -> 91cda512bee8. Reason: Read the diff of each pinned file. core migrate_filenames.rs: number-collision skip reason and check, narrowing zero-padding, prefixed mispadded names, stale_pins detection. cli migrate_filenames.rs: stale_pins in the report with a stale-pins notice, a doc comment on write_plan and a unit test of the failed-rename path. The integration test file gained four tests for these. The documented behaviour is unchanged where not stated in the new SPEC-14 text. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` a60c9c61b94c -> bc2e870defc6. Reason: Read the diff of each re-pinned file against main and the claim still holds. check_integration.rs: the ADR-0001 waiver fixture's H1 gains the citation-fixture marker text and every_header_reading_rule_reports_a_header_none_type_as_out_of_scope declares the new rule's required options; no assertion changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Bumped to `0.19`. Evidence pins re-baselined for this change (the `Re-baselined` row above); the specification text is unchanged. **Why:** a revision-log entry that adds a structural change bumps `Version`. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` bc2e870defc6 -> 3441046fd344. Reason: check_integration.rs changed by test hardening only: the three tests that need chmod to deny access now start with common::permission_test_can_run, so they skip loudly as root and fail in CI instead of passing silently, and 3 not-exit-0 assertions now pin the exact exit code; no assertion of the recorded behaviour was weakened **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.20`. The test files this spec's evidence pins were hardened (exact exit codes, isolated git, visible root skips); the pins are re-baselined in the row above and the specified behaviour is unchanged. **Why:** the review's test findings; a re-baseline row is structural, so the version moves with it. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` f3fe484ef1e8 -> 64623ff25255, `rust/crates/urzua-cli/tests/check_integration.rs` 3441046fd344 -> 919b855ba25b. Reason: Read the diff of each pinned file against main and the claim still holds. migrate.rs: migrate config strips a leading BOM before parsing the config text; nothing else changed; check_integration.rs: the init-then-check blockquote test also enables header.required-fields after declaring required_fields, because adopt now withholds that rule; other tests unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.21`. Evidence pins re-baselined for this change (the `Re-baselined` row above); the specification text is unchanged. **Why:** a revision-log entry that adds a structural change bumps `Version`. | **structural** |
> | 2026-11-14 | Bumped to `0.22`. `migrate filenames` also reads a `./` citation as a repository path from a file in another directory, and its report gains `population`, the number of records examined. **Why:** an external review found `./docs/adr/...` citations missed and a run that skipped everything reported `ok` with no count. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 919b855ba25b -> 6d2ad3bf8830, `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` f5b90c25b3a3 -> f317e30385e4, `rust/crates/urzua-core/src/migrate_filenames.rs` a7126c7f473c -> 2f2909ef5516, `rust/crates/urzua-cli/tests/migrate_filenames_integration.rs` 91cda512bee8 -> 751e8533f5ca. Reason: Read the diff of each re-pinned file against main: cli migrate_filenames.rs reports population; check_integration.rs fix fixtures create the file their record cites; migrate_filenames_integration.rs adds the ./ citation and population tests; core migrate_filenames.rs reads ./ citations as repository paths and counts population. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.23`. The pins re-baselined above follow code changed for `MILE-266` and `MILE-267` (printed next actions that run as printed, a revision log in every built-in template); nothing this spec states changes. **Why:** the re-pin rows are structural and `revision-log.version-bump-required` asks for a bump. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` a8b30583f965 -> 05e59940a866. Reason: migrate.rs only gains rejected_values and waiver_fields in its RecordTypeConfig literal, both None. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.24`. Re-pinned the evidence `MILE-233` changed (the rule vocabulary read from configuration); what this spec states is unchanged. **Why:** a re-pinned versioned spec carries a version above main's. | **structural** |
> | 2026-11-16 | Bumped to `0.25`. `migrate ids` reports `written`, and a record of a `header_shape: none` type is skipped with a reason naming it and a warning notice, instead of `ok` with "no header-shaped region found". Decided by the builder on 2026-11-16, pending maintainer review. **Why:** `MILE-265` -- the walkthrough of 2026-11-15 saw `migrate ids --apply` report `ok` on a headerless corpus and write nothing. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 64623ff25255 -> 7d227819d3a9. Reason: migrate.rs: migrate ids now reports a written count and skips a header_shape none record with a reason and a warning notice; the backfill of headed records is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 64623ff25255 -> 8edaa0310f6a. Reason: migrate.rs only fills the new next field of a schema-version Failure, with no behaviour change; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/src/commands/migrate.rs` 7d227819d3a9 and 8edaa0310f6a -> 3475f2a01918; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **structural** |
> | 2026-11-16 | `migrate ids --apply` whose every candidate belongs to a `header_shape: none` type reports `status: not-run` and exits 2. Same `0.25`. Decided by the builder on 2026-11-16, pending maintainer review. **Why:** review of PR 550: `ok` and exit 0 on a run that wrote nothing. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 3475f2a01918 -> 5e8564d2ae6e. Reason: migrate.rs: migrate ids reports written, skips a header_shape none record with a reason and notice, and reports not-run exit 2 when it could write none **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 8edaa0310f6a -> 5e8564d2ae6e. Reason: migrate.rs: migrate ids reports written, skips a header_shape none record with a reason and notice, and reports not-run exit 2 when it could write none **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.26`. Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 05e59940a866 -> 5ba4b84d657f, `rust/crates/urzua-cli/tests/check_integration.rs` 6d2ad3bf8830 -> 464326b8c43f. Reason: migrate.rs: the only change on this branch is one added `hooks: Default::default()` field in a Config struct literal, needed by the new optional hooks key, merged with main's own change to the file; behaviour this record cites is unchanged. check_integration.rs: hand-written hooks, including this repository's own, are now expected as installed-unmanaged-call; the other tests are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 464326b8c43f -> 828702780265. Reason: check_integration.rs: hand-written hooks, including this repository's own, are now expected as installed-unmanaged-call; the other tests are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 5e8564d2ae6e -> ba221738b8cb, `rust/crates/urzua-cli/tests/check_integration.rs` 6d2ad3bf8830 -> 03a0f940f65e, `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` f317e30385e4 -> 861ab480739b, `rust/crates/urzua-cli/tests/migrate_filenames_integration.rs` 751e8533f5ca -> 8690c344945a. Reason: migrate.rs refuses to back-fill a Stable-Id into a record a path gate covers; check_integration.rs gains a test that migrate ids refuses a path-gated record; migrate_filenames.rs writes nothing when a path gate covers a file it would rewrite or rename; migrate_filenames_integration.rs gains a test that a path-gated rename writes nothing; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.26`. Re-pinned the evidence `MILE-288`, `MILE-289` and `MILE-290` changed (the pin attestation rule, path gates on write commands, one definition of blank); what this spec states is unchanged. **Why:** a re-pinned versioned spec carries a version above main's. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/tests/check_integration.rs` (Realized-by) 03a0f940f65e and 828702780265 -> f2601b80e318; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. `Version` is set to 0.27 by this merge, the next number above the higher side's 0.26, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.26, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 5ba4b84d657f -> 80d0f7238edb, `rust/crates/urzua-cli/tests/check_integration.rs` f2601b80e318 -> c2c6812a4445. Reason: Adds declared target types for reference fields (MILE-259). config.rs: a pointer_fields entry may be {name, targets} (the typed parse keeps only names), Config gains a skipped pointer_targets map, RelationPair gains optional target_types, a new load error InvalidPointerTargets; every other key unchanged. rules: new rule pointer.target-type (catalog.rs, pointer.rs, table.rs, default-on at error, not-enabled when nothing is declared); relation.rs cross-type-disallowed defers to it for a claim outside target_types. graph.rs lists relation-pair edges. fix.rs, migrate.rs, property.rs, type_scope.rs, sequence.rs: test fixtures add the new fields only. check_integration.rs: the header-none fixture declares a target list so the new rule is exercised. SPEC-3 documents the keys. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 80d0f7238edb -> 1d9d923e344e, `rust/crates/urzua-cli/tests/check_integration.rs` c2c6812a4445 -> b129cc4d4755. Reason: check_integration.rs: merged main, whose header-none census fixture declares Parent as {name, targets}; this branch adds field_values to the same fixture so field.value-not-declared is held to the out-of-scope census; migrate.rs: merged main unchanged here; a test fixture's RecordTypeConfig literal gains field_values: None **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 1d9d923e344e -> 663199b0ceb7. Reason: rust/crates/urzua-core/src/migrate.rs: a test fixture that builds a Config gains the new declared_status_entries field; no production code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: asserted, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 663199b0ceb7 -> b3cbd4574033. Reason: migrate.rs: test and fixture Config literals gain the part_of and export fields; no production behavior changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-20 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` b129cc4d4755 -> 2dfb5060f1e8. Reason: section.decided-body-changed was added: a RULE_ constant in catalog.rs, a RuleDef entry in table.rs, a module line in rules.rs, DecidedBodyOpts in options.rs, two RuleSetting options and a load check in config.rs, the merge base's copy read for the new rule in check.rs, one id in NOT_YET_RELEASED and a header-none test arm in the integration tests, and SPEC-3 and SPEC-2 prose and rows. Existing rules and every claim each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` ba221738b8cb -> 6dce9b7d5094. Reason: Read the diff of rust/crates/urzua-cli/src/commands/migrate.rs against main. rust/crates/urzua-cli/src/commands/migrate.rs: the schema-version Failure literal gains kind config; nothing else changed. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 6dce9b7d5094 -> 7c3ec1b36d69, `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` 861ab480739b -> 925fb54633a5. Reason: Read the diff of rust/crates/urzua-cli/src/commands/migrate.rs, rust/crates/urzua-cli/src/commands/migrate_filenames.rs against main. rust/crates/urzua-cli/src/commands/migrate.rs: Failure now carries a non-optional kind and has no conversion from a bare message, so a refusal states its kind where it is made; its argument-free steps are tagged environment, its configuration reads config; also rust/crates/urzua-cli/src/commands/migrate_filenames.rs: Failure now carries a non-optional kind and has no conversion from a bare message, so a refusal states its kind where it is made; its lock failure is tagged environment. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 2dfb5060f1e8 -> 29a42827e725. Reason: Read the diff of each pinned file; MILE-378 adds evidenced_by and the evidence.accepted-uncited rule, and no existing behaviour changes. rules.rs: declares the evidence module and the rule id constant. rules/table.rs: one RuleDef entry for the rule (options statuses, tiers; population record). rules/catalog.rs: the rule id in the catalog list. rules/back_pointer.rs: the evidence collector also records each Verifies: citation's file and line in a new test_citations map; the existing code and test sets are unchanged. config.rs: the statuses and tiers rule options and their option-table entries. report.rs: an optional evidenced_by on the explain report and an evidenced_by list on each exported record. commands/explain.rs: a record id resolves to its record's path (a path that exists wins) and a record path gains evidenced_by. commands/export.rs: each exported record carries evidenced_by, with a notice if the Verifies: comments cannot be read. commands/check.rs: the back-pointer sources are read when this rule is the only one selected. tests/check_integration.rs: the every-rule fixture declares tiers for the new rule. SPEC-3: a new section documents the rule's options. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` b3cbd4574033 -> 0d37aed1e49b. Reason: Read the diff of each pinned file. migrate.rs: a test fixture's RecordTypeConfig literal sets the new `recursive` field to false; no code or assertion changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 0d37aed1e49b -> 10f9c7304d40, `rust/crates/urzua-cli/tests/check_integration.rs` 29a42827e725 -> bd7f50b0aefb. Reason: check_integration.rs: the header-none census fixture also declares `field_formats` so field.value-format is held to the out-of-scope census (MILE-381); no other test changed; migrate.rs: one RecordTypeConfig literal gains `field_formats: None` (MILE-381); no migrate behavior changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 10f9c7304d40 -> 93df8804f654. Reason: migrate.rs: its RecordTypeConfig struct literal gains `schedule: None` for the new per-type key; no behavior changed (MILE-410) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` bd7f50b0aefb -> 0bdf91e97a34. Reason: check_integration.rs: the header-none census fixture's note type also declares `schedule: {target: Date}` so schedule.past-target is held to the out-of-scope census (MILE-410); no other test changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate_filenames.rs` 2f2909ef5516 -> fddf758b281f. Reason: Read the diff of each pinned file. migrate_filenames.rs: a test helper builds IdentityDecl with Some(pattern) and field None; no behaviour change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Bumped to `0.28`. `migrate filenames` skips a folder record with the reason `folder-record` rather than renaming its entry file. **Why:** `MILE-380`, `ADR-111`: a record whose path is a folder's entry file takes its id from the folder name. | **substantive** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 10f9c7304d40 -> ca3eed857060, `rust/crates/urzua-core/src/migrate_filenames.rs` fddf758b281f -> 654d7f18c094. Reason: migrate.rs: test fixtures' RecordTypeConfig literals gain layout and entry; no code change; migrate_filenames.rs: a folder record is skipped with reason folder-record **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/migrate.rs` (Realized-by) 93df8804f654 and ca3eed857060 -> 0abb171286e0, `rust/crates/urzua-core/src/migrate.rs` (Realized-by, occurrence 2) 93df8804f654 and ca3eed857060 -> 0abb171286e0; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 0bdf91e97a34 -> a1084240daf1. Reason: ADR-114 (#795, Apply cards 2484 and 2507): .git-hooks pre-commit and pre-push print the not-run report and let the action through; .urzua/config.yaml sets protected-paths on_unjudged allow and refuse_at_edit; .claude/settings.json and the harness lock regenerated; AGENTS.md describes the narrowed refusal; check_integration.rs hook tests rewritten to the report-only hooks **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` a1084240daf1 -> 68359d88311a. Reason: cargo fmt on check_integration.rs: the hook tests Apply 2484 rewrote are reformatted (line wrapping only, no assertion changed) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 68359d88311a -> ac39bfe93e08. Reason: Read the diff of each re-pinned file against main since the old pin (MILE-227, `urzua audit` removed), and the claim each record makes about it still holds. check_integration.rs: the tests that ran `audit` now run `check` over the same fixtures with the same assertions (the audit-equals-check comparison and the `audit --help` test are dropped; test names, fixtures and the claims they pin unchanged). **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` ac39bfe93e08 -> a301c9799dd4. Reason: Read the diff of check_integration.rs against the last pin (MILE-227 review fixes) and the claim each record makes about it still holds. check_integration.rs: seven tests that run check are renamed from audit_* (and init_does_not_warn_about_audit_...) to check_*; their fixture directory names and two local variables are renamed; audit_discloses_an_identity_collision_... is deleted because it duplicated check_discloses_an_identity_collision_... line for line; no assertion changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 68359d88311a -> a14861923fda. Reason: check_integration.rs: the header_none all-rules fixture gains a section.amendment-dated arm (decision_types, amendment_marker, appendable_sections) so the rule loads; suggested_action_integration.rs: the shipped-rule count goes from 87 to 88; no other assertion changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/tests/check_integration.rs` (Realized-by) a14861923fda and a301c9799dd4 -> 43f6992d4559; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 0abb171286e0 -> ac9fa7424643, `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` 925fb54633a5 -> c02d5021068c, `rust/crates/urzua-cli/tests/migrate_filenames_integration.rs` 8690c344945a -> a7bd1d9b3e0e. Reason: MILE-234 read the diff of each pinned file: migrate_filenames.rs: the scan size is read from config, default unchanged; migrate_filenames_integration.rs: gained two tests for max_scanned_bytes; migrate.rs: only its test Config literal gained waive and migrate defaults. The pinned claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.29`. States that `migrate filenames` does not read a tracked file larger than `migrate.max_scanned_bytes`, default 2 MiB as it was, and that the key is configurable (`SPEC-3`). **Why:** `MILE-234`: the bound was a constant in the command and the spec did not state it. | **substantive** |
> | 2026-12-11 | Bumped to `0.30`. `migrate filenames` reports each tracked file larger than `migrate.max_scanned_bytes` in `unscanned` and an `unscanned` notice, and says under `--apply` that the renamed records may still be cited from them; the claim that such a file is neither read nor reported is removed. **Why:** `MILE-234`: a file skipped without a word left dangling citations unreported. | **substantive** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` c02d5021068c -> 381231bd6bc0, `rust/crates/urzua-cli/tests/migrate_filenames_integration.rs` a7bd1d9b3e0e -> 836683c13b0d. Reason: MILE-234 read the diff of migrate_filenames.rs and its test: the report gains unscanned and an unscanned notice, which this spec now states **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Bumped to `0.31`. `unscanned` lists every tracked file the run did not search, each with a `reason` (`over-limit`, `unreadable`, `not-utf8`, `not-a-file`) and the key `file`, not only the files over `migrate.max_scanned_bytes`; the notice names the first five and how many more. **Why:** `MILE-234` review: an unreadable file, a file that is not UTF-8 and a symlink were still skipped without a word. | **substantive** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` 381231bd6bc0 -> 184b22a32149, `rust/crates/urzua-cli/tests/migrate_filenames_integration.rs` 836683c13b0d -> 01268b37e162. Reason: MILE-234 read the diff of each pinned file: migrate_filenames.rs lists every tracked file it did not search under unscanned with a reason (over-limit, unreadable, not-utf8, not-a-file) and caps the notice at five files; migrate_filenames_integration.rs gained tests for each reason, the scan-limit boundary and the notice cap, and reads the file key; SPEC-14 states it **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 0abb171286e0 -> ac9fa7424643, `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` 925fb54633a5 -> 184b22a32149, `rust/crates/urzua-cli/tests/migrate_filenames_integration.rs` 8690c344945a -> 01268b37e162. Reason: Read each pinned file's diff against origin/main: the merged files are main's current content plus MILE-234's own change only (config.rs waive/migrate/new authoring keys, waive.rs, migrate_filenames.rs, new_refs.rs and their tests, and SPEC-3, SPEC-12, SPEC-25 prose); main's changes in the same files were merged unchanged and the claims still hold **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 43f6992d4559 -> 8436b9fb4ffb. Reason: Read the diff of check_integration.rs against origin/main: the only change is one arm in the test's per-rule config helper giving document.resolution its required documents option, so the header_none check can load the config that now contains the rule; no assertion changed and the claim still holds. judged_corpus/mod.rs gains the same one arm for the same reason. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 8436b9fb4ffb -> 182990f496fa. Reason: check_integration.rs: the all-rules header-none fixture type gains a Priority field and schedule.priority, require_priority and max_in so the two new schedule rules are examined; table.rs: adds the schedule.priority-missing and schedule.priority-cap rule definitions, default-on entries and Declaration variants; check.rs: declaration_read_by names the two new declarations; catalog.rs: adds the two rule id constants; schedule.rs: Schedule gains require_priority and max_in with load validation; SPEC-3: documents the two keys and bumps Version to 0.212; README.md: rule count 89 to 91 and the schedule family row; SPEC-2: regenerated rule table; no existing behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs` 182990f496fa -> 22db17be93b7. Reason: check_integration.rs: the headerless-type fixture declares statuses.superseded so relation.supersession-status has a record to count out of scope; no assertion changed (MILE-440) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Bumped to `0.32`. `migrate ids` reads the header back before writing it, and neither `migrate ids` nor `migrate filenames` writes a record with conflict markers. **Why:** `BUG-307` and `BUG-309`: an inserted line could leave a header nothing could read. | **substantive** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 7c3ec1b36d69 -> eaec1f5cc576, `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` 184b22a32149 -> ce8c0e909a0d. Reason: migrate.rs places Stable-Id through the shared header writer, which reads it back, and refuses a record with conflict markers; ordinary records get the same bytes; migrate_filenames.rs refuses the run when a file it would write has conflict markers (BUG-307, BUG-308, BUG-309) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 7c3ec1b36d69 -> cb650f2a6980. Reason: migrate.rs shows the configuration's repository path when it is named through a link; no migration changed (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/src/commands/migrate.rs` (Realized-by) cb650f2a6980 and eaec1f5cc576 -> b5e15874b016; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate_filenames.rs` ce8c0e909a0d -> 42aabd20b069. Reason: migrate_filenames.rs: a renamed record notes its folders so that they are synced, and the folders of the rewritten citations are synced before the renames start (BUG-328); the plan, the writes and their order are unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
