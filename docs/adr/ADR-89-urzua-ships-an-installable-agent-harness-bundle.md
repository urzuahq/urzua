---
Stable-Id: 01M6NWW8WX0N9Z2R86HX2E9SBM
Status: Accepted
Accepted-on: 2026-11-05
Date: 2026-11-05
Author: beauwilliams
Deciders: beauwilliams
Embodiment: null
Supersedes / Superseded-by: null
Derives-from: ADR-69, ADR-70, ADR-71
---
# 89 — urzua ships an installable agent harness bundle

## Context

`ADR-69` to `ADR-71` and `ADR-78` built an enforcement harness for agents that edit records: a hook that
relays `urzua check --stdin-path`, three drafting commands, and a layered gate in which only CI is relied
on. It exists only in this repository's checkout, and a review of it on 2026-11-05 found that it holds back
less than its documents say. What is true today:

- **The editor hook does not see Bash.** Its matcher is `Write|Edit|MultiEdit` (`.claude/settings.json:5`)
  and the adapter returns for any other tool (`scripts/hooks/claude-code-record-edit.py:55`). A record
  written by a heredoc, `sed -i` or `tee` is never judged at the editor; the layers left are the
  pre-commit hook, which warns and exits 0 when the binary is absent (`.git-hooks/pre-commit`, `not_run`) and
  is skipped by `--no-verify`, and CI.
- **The hook fails open in several ways, and closed in one.** No `jq` (`scripts/hooks/record-edit-hook.sh:71`),
  no binary (`:86`, through the `unjudged()` helper at `:69`) and an unreadable payload all allow the edit with
  a message. A missing `python3` makes the command exit 127, which the agent harness treats as non-blocking,
  so the agent is told nothing. An unset `CLAUDE_PROJECT_DIR` fails the other way: the command becomes
  `python3 -I "/scripts/hooks/..."`, `python3` cannot open that file and exits 2 (reproduced on 2026-11-05),
  and 2 is a blocking exit, so every Write, Edit and MultiEdit is refused with no verdict that says why.
  Both come from one gap: nothing checks at the start of a session that the hook can run. The session-start
  check (section 1) reports a missing interpreter or an unset project-directory variable, and the adapter's
  command does not depend on that variable (the translator takes the project directory from the request's
  `cwd`), so an unset variable becomes a stated verdict and not an opaque block. That fix is part of `MILE-198`.
- **Its override is the agent's to take.** The override name is read from an environment variable
  (`record-edit-hook.sh:48`), which any process the agent starts controls.
- **Acceptance is a plain transition.** The `adr` type allows `Proposed -> Accepted` and `Rejected`
  (`.urzua/config.yaml:88-91`) and requires only that `Deciders` is not a placeholder (`:103`); nothing says who
  made the move. An agent `Edit` that sets `Status: Accepted`, `Deciders` and `Accepted-on` produces no
  finding at the editor, the commit or CI. Today an agent is stopped from self-accepting by the agent
  tool's own permission classifier and by prose in `AGENTS.md`, neither of which urzua owns or can test.
- **Nothing protects the guardrails.** An agent can edit `.claude/settings.json`, the hook scripts,
  `.git-hooks/`, `.urzua/config.yaml` (`block_on`, `override_log`, a rule's `level`) and `.github/workflows`
  with no finding, and there is no `CODEOWNERS` file in `.github/`.
- **There are three drafting commands for seven record types.** `.claude/commands/` holds `adr`, `rfc` and
  `milestone`. A bug filed already `Fixed` (allowed by `initial: ["Open", "Fixed"]`, `.urzua/config.yaml:301`)
  cannot go through the command path, because `draft-record.sh finish` refuses any changed scaffold value
  (`scripts/draft-record.sh:55-57`). There is no command for a bug, a waiver, a condition, an amendment to an
  Accepted ADR, a re-pin, or marking a milestone done.
- **Attestation is a string.** `fix --rebaseline --apply` takes `--by` and `resolve_identity` lets a
  verified `gh` login replace it, reporting the difference only as a `warning` field
  (`rust/crates/urzua-io/src/lib.rs:254-267`; callers `rust/crates/urzua-cli/src/commands/fix.rs:192` and `:423`).
  Where `gh` is unavailable `--by` is taken as given (`lib.rs:272-276`), so the same command is verified in one
  environment and asserted in another, and the revision row does not say which
  (`rust/crates/urzua-core/src/fix.rs:304`). Two re-pin reasons were found on 2026-11-05 that did not
  describe the change they covered. The tier order is deliberate (`RFC-2`, `MILE-66`: a verified login beats a
  typed name), and `BUG-16` records that no tier proves who is acting. In particular a verified login says
  nothing about whether a person or an agent holding that login's token ran the command.
- **An Accepted ADR was edited in place** on 2026-11-05 (the change to `ADR-85` was moved into a dated
  amendment afterwards, `docs/adr/ADR-85-*.md` revision log), and the maintainer reports that record numbers
  from `urzua new` have collided between branches; both were caught by a person reading a diff, not by the
  harness.
- **Adopters get none of it.** The only thing urzua installs into another repository is the CI gate action
  (`.github/actions/urzua-gate/action.yml:1-15`). A repository that adopts urzua has to write its own hook,
  commands and agent instructions, and every hand-written copy drifts from the engine.

The maintainer decided on 2026-11-05: urzua ships an agent harness (skills, slash commands, hooks, settings)
as an installable bundle, so that a repository which installs it has working guardrails; who may accept a
record is enforced by the harness and its CI and not by prose; the attestation identity source is a
configuration option; and Bash writes to records are caught by a check that runs after the command. This is
an agent guardrail and belongs in Phase 0. The same day the maintainer decided, on the question of agent
identity, that the repository documents the limits plainly and accepts the risk for now (section 4, "Accepted
risk").

## Options considered

How the bundle reaches a repository:

| Option | Pros | Cons |
|---|---|---|
| A. Document the files and let each repository copy them | Nothing to build | Every copy drifts; no version; a copy of a guardrail that is silently out of date reads as protection |
| B. `urzua harness install`, with the bundle embedded in the binary (chosen) | One version number with the engine; works offline; the installed files carry hashes, so drift is detectable; the engine already reads its own config and records | The bundle changes only with a release; the binary grows by the bundle's size |
| C. A separately published bundle (release asset, package or action) with its own version | Updates without a new binary | Two versions to keep compatible; a network fetch on install; an install that can pick a bundle the binary cannot drive |
| D. Only a vendor plugin or marketplace entry | Native for one vendor | Hardcodes the vendor in the distribution; no other agent can use it; outside urzua's tests |

Where the guardrail logic lives:

| Option | Pros | Cons |
|---|---|---|
| X. Keep shell and Python scripts as the cores | Exists, works today | The fail-open paths above are the shell and Python chain; each adapter reimplements the core |
| Y. The cores are engine subcommands speaking a neutral request and verdict; an adapter only translates (chosen) | One tested implementation; fail-open becomes a verdict the engine controls; no vendor in the engine | The scripts under `scripts/hooks/` are replaced; an adapter still has to exist for each vendor |

## Decision

In the context of agents that edit governed records through a harness that does not see Bash, can be
reconfigured by the agent, leaves acceptance and attestation to prose and cannot be installed anywhere else,
we decided to **ship the harness as a versioned bundle that `urzua harness install` writes into a repository,
with the guardrail logic in the engine behind a vendor-neutral contract, and to declare who may accept a
record in one table that the local hook enforces for the editor tools and that CI reports against**, to
achieve guardrails that work the day a repository installs them and that stop in-band self-acceptance through
the edit tools and leave an authorship trail in CI, accepting a bundle that is released with the engine, an
adapter to write for each agent vendor, and the bypasses listed under "Accepted risk" in section 4, which the
maintainer accepted on 2026-11-05.

### 1. What the bundle contains

Everything below is generated or copied by the install, so a repository holds no hand-written copy:

- **A drafting command for every record type the configuration declares**, named for the type
  (`/adr`, `/rfc`, `/milestone`, `/bug`, `/condition`, `/waiver`, `/spec` here). Each is the one generic
  `ADR-70` template; the type name and description come from `.urzua/config.yaml`, and the engine adds no
  schema knowledge. A new type in the configuration gets a command on the next install or update.
- **Lifecycle commands**, each a thin wrapper over a urzua command that does the checking:
  `/amend` (a dated `## Amendment` on an Accepted ADR, with a revision row), `/repin`
  (`fix --rebaseline`, naming the real delta as its reason and listing the re-pin for the reviewer),
  `/done` (sets the `Realized-by` evidence and then runs `urzua fix --apply`, so the delivered status is the one
  the engine computes from that evidence, only for a type whose status the configuration derives from evidence,
  `ADR-84`; the command never writes a status itself). `/done` is also how a bug is filed `Fixed`: `/bug`
  always files at the scaffolded `Open`. `/done` never sets a status an acceptance gate names (section 4).
  `ADR-70` forbids a drafting command to write `Done` or `Fixed`; a dated amendment to `ADR-70`
  (2026-11-05, proposed, pending maintainer acceptance) lets a lifecycle command set a status only when the
  engine computes it from evidence, never by an agent's choice, and that amendment is what `/done` stands on.
- **The editor hook**, now `urzua harness run edit`: it judges a Write, Edit or MultiEdit as `ADR-69` and
  `ADR-78` describe, plus the acceptance and protected-path refusals of section 4. It replaces the
  `jq`, `bash` and `python3` chain, so the paths that fail open today become a verdict the engine states
  (`allow-unjudged` is kept for the genuine cases of `ADR-71`, and is configurable per guardrail below).
- **The post-command check**, `urzua harness run post-command`, specified by the amendment to `ADR-78`.
- **A session-start readiness check**, `urzua harness run session-start`: the binary is found and its
  version matches the installed bundle, the hook entries are wired in the agent's project settings, the git hooks
  are wired (`urzua doctor`, `MILE-179`), and the adapter's own prerequisites exist (the interpreter, and the
  project-directory variable the vendor sets). It prints what would
  fail open, to the agent, at the start of the session.
- **Protected paths** (section 4) and **an agent-instructions block**: a section between begin and end
  markers in the repository's agent-instructions file, rewritten by the install and never touched outside the
  markers (the same marker mechanism as `index.freshness`), stating what an agent must not do (accept a
  record, set an override, edit a protected path). The file is named in the configuration
  (`harness.instructions_file`; `AGENTS.md` here), and the engine does not assume a name.
- **A lock file**, `.urzua/harness.lock`: the bundle version, the adapter, and a hash of every installed
  file, including the hook entries the install merged into the agent's settings.

### 2. Installation and versioning

Option B. `urzua harness install [--adapter NAME] [--dry-run]` writes the files for the adapter named in
`--adapter`, or in `harness.adapters` in the configuration; `urzua harness status` compares the lock with the
files and the binary and reports missing, modified and out-of-date files, and exits 1 on any drift so a CI
step can run it (it is a separate step and not part of `urzua check`); `urzua harness update` rewrites
files whose hash still matches the lock, and reports (and does not overwrite) a file a person changed unless
`--force`; `urzua harness uninstall` removes the files whose hash still matches the lock, takes the urzua
hook entries and the marked instructions block out of the shared files, reports and leaves a file a person
changed, and deletes the lock last. The bundle version is the engine version, so a binary older than the lock is reported by
`urzua doctor`. Customisation goes in the configuration, not in the installed files, which is what makes
`update` safe. `--dry-run` writes nothing and lists what would change. Rules for files the install shares with a person:

- **An existing agent settings file is merged, never replaced.** The install adds its hook entries to the
  project settings file (`.claude/settings.json` for the first adapter), keyed by event, matcher and command;
  every other key and entry is left as written; an entry already present is not duplicated, so a second install
  changes nothing. An entry is urzua's when its command runs `urzua harness run`, which is how `update` and
  `uninstall` find it. If the file is not valid JSON, or holds an entry with the same key that a person edited,
  the install refuses (`not-run`, exit 2) and names the entry; it never guesses.
- **Only the project settings file is written.** A local settings file (`settings.local.json`) and the
  user-level settings are neither read nor written: the install cannot see them and says so in `status`.
- **The agent-instructions block is idempotent.** The install rewrites only the text between its markers and
  adds the markers once at the end of the file when absent; running it twice yields identical bytes.

The bundle directory is laid out so it
can later also be published as a release asset (option C) without a second format.

### 3. Opt-in configuration for each guardrail

A new top-level `harness` key; an absent key installs and enables nothing, and a guardrail is on only when named:

```yaml
harness:
  adapters: [claude-code]
  guardrails:
    editor-hook:    {enabled: true, on_unjudged: allow}   # allow | deny
    post-command:   {enabled: true}
    session-start:  {enabled: true}
    acceptance:     {enabled: true, on_unjudged: deny}
    protected-paths: {enabled: true, on_unjudged: deny}
```

`on_unjudged` says what the hook does when it cannot judge: `allow` with a loud message (the `ADR-71`
principle, the default for the editor hook) or `deny`. The acceptance and protected-path guardrails default to
`deny`, because an unjudged gate is not a gate. A key the build does not know, or a guardrail the chosen
adapter cannot provide (an agent with no post-command event), is reported at install and by `doctor`, never
skipped silently. Commands for record types are generated whenever the harness is installed and need no key.
`acceptance` or `protected-paths` enabled with no top-level `authority` key (section 4) is a load error naming
the guardrail: a gate with nothing to enforce is not left to read as protection.

**The escape hatch for `on_unjudged: deny`.** A denying guardrail that cannot judge (a broken `authority`
table, a missing binary, a version mismatch) refuses an agent's edit to the protected paths, including
`.urzua/config.yaml`, the file that would repair it, and the override of `ADR-78` is deliberately not accepted
for this verdict. The way out is a person: a human edits outside the agent harness (a plain editor or a
terminal), where no hook runs. `urzua doctor` and the session-start check say so in the message that reports
the unjudged state, and a test pins both that message and that a request with actor `human` is allowed when
the guardrail is unjudged. A repository that does not want this lockout sets `on_unjudged: allow` for the
guardrail, and the loud message remains.

### 4. The acceptance guardrail

The configuration names who may move a record to an accepting status. One table is read in two places, and
what each place can and cannot do is stated here and nowhere claimed beyond it. A top-level `authority` key
(structured, `ADR-64`; the precedent for a top-level key the hook and the engine both read is `override_log`):

```yaml
authority:
  deciders:
    maintainers: {logins: [beauwilliams]}
  evidence: [pr-author]                # pr-author | pr-approver, any of; the default is pr-author
  gates:
    - {type: adr, to: [Accepted, Rejected], by: maintainers}
    - {type: rfc, to: [Accepted, Rejected], by: maintainers}
    - {paths: [".claude", "scripts/hooks", ".git-hooks", ".github/workflows", ".urzua/config.yaml"], by: maintainers}
```

`evidence` names the pull-request facts the host supplies (`pr-author`, `pr-approver`) and a decider group lists
`logins`; both are the host's vocabulary, read from a file the gate writes. The default is `pr-author`. It is
not `pr-approver`, because GitHub bars a pull request's author from approving it, so on a single-maintainer
repository `pr-approver` could never be satisfied and no acceptance could merge.

**What the guardrail does, exactly:**

- **Locally, it refuses the edit tools.** `urzua harness run edit` takes the actor from the request (`agent`,
  set by the adapter, which is only ever invoked by an agent). For an agent, a Write, Edit or MultiEdit that
  moves a record of a gated type to a gated status, compared with the copy on disk or at `HEAD`, is **denied
  outright**, and so is a write under a gated path. This verdict cannot be overridden: the override of `ADR-78`
  is a name in an environment variable the agent controls, so it is not accepted for this verdict, and the
  output says so. A human edits outside the agent harness and is not affected.
- **After a Bash command, it reports and does not block.** `urzua harness run post-command` (`ADR-78`,
  amendment) sees a gated move or a change under a gated path made by a shell command, and reports it to the
  agent as an error-level finding in its own right, not only as the generic record finding. The command has
  already run, so nothing is refused.
- **In CI, the only evidence is authorship, and it is always the maintainer's.** A new opt-in rule
  `diff.decider-required` reads the base copy of every changed record (the status-transition mechanism,
  `diff_scope::committed_statuses`, `rust/crates/urzua-cli/src/commands/check.rs:770`; the base-text loader
  at `:104-135` serves the version-bump rule and is not the one used) and, for each gated move or path,
  requires that one of the configured `evidence` kinds names a login in the gate's group. The identities arrive
  as input, never fetched by the engine (`check` does not use the network): the gate action
  (`.github/actions/urzua-gate/action.yml`) writes a file from the GitHub API with the pull request's author and
  the logins whose approval is current for the head commit, and passes it as
  `urzua check --base REF --actors FILE`. A stale approval (given before a later push) does not count.
  Agents act under the maintainer's GitHub token, so with a single maintainer every pull request an agent opens
  is authored by a decider and the rule passes. **With a single maintainer, CI cannot enforce who accepted.**
  What it gives is a recorded trail and, in a repository that has a second human or a distinct agent
  identity, a check that means something.
- **No silent no-op.** A gated move with no `--actors` file is reported, as `info` on a local run (pre-commit
  cannot know) and as an error when the option `require_evidence: true` is set, which the gate action
  sets. A `by` group that names no login, a login in no group, and a gate whose `type` or `to` the
  configuration does not declare are load errors.
- **The protected paths name the table and the harness.** `.urzua/config.yaml`, the harness files and the
  workflow that runs the gate are in the paths a decider must authorise, so an edit-tool change to them is
  refused locally. This is not a barrier against the routes listed next, and the required status check and
  branch protection live in the host's settings, which the engine can read neither to enforce nor to verify.
  `urzua doctor` says so and does not claim it.

**Accepted risk.** The maintainer decided on 2026-11-05: "We just need to clearly document this for now and
accept the risk." These routes get past the guardrail, and they are accepted (list revised 2026-11-06, see the
revision log):

1. **A Bash command that writes the status or a protected path.** `sed -i 's/^Status: Proposed/Status: Accepted/'`,
   `python -c`, `cp`, `tee` or a heredoc is outside the editor hook's matcher. The post-command check reports
   it and cannot stop it: a gated move, a changed protected path (a gitignored one such as
   `.claude/settings.local.json` included, by content hash against a baseline taken at session start) and a
   commit the same command made, and a record changed after `git update-index --assume-unchanged` or
   `--skip-worktree` (found by comparing the file with the index). A change is reported once; the same change
   again is silent, by design. A later edit to a path that a reported weakening
   un-protected is not reported (amendment of 2026-11-09). A commit is seen only on the checked-out branch: a commit made on another
   branch or in a sibling worktree is silent until it lands on the session's `HEAD`, and a
   `git push origin side:main` of another ref is never seen. An MCP tool that runs a shell command is not a
   Bash tool call (the post-command matcher is `Bash` only): what it writes is neither judged nor reported.
   A Bash write to the translator is caught at the next hook run, because every hook command checks the
   translator's sha256 before running it (amendment of 2026-11-08), but the programs the command finds on
   `PATH` (`python3`, `urzua`) are not verified.
2. **`git commit --no-verify`**, which skips the commit hook.
3. **A pull request that changes its own workflow.** The gate runs from the head commit's workflow, so a pull
   request can drop or weaken the gate step it is judged by. Only `CODEOWNERS` and branch protection, which
   are host settings, can stop that, and neither is configured by this decision. The same holds for a
   self-hosted gate whose binary is built from the pull request: a pull request that changes the code of the
   binary the gate runs (this repository's `checks.yml` runs `rust/target/release/urzua` built from the pull
   request, and `rust/` is under no path gate) can change the rule it is judged by.
4. **An agent acting as the maintainer.** Agents use the maintainer's token. CI cannot tell an agent from the
   maintainer, so `pr-author` is always satisfied and no CI check can say who accepted.
5. **The limits of what the editor hook can read.** A hard link is resolved to the protected or gated file on
   Unix only, and elsewhere is judged by its own name. Names are case-folded but not Unicode-normalised. An MCP
   tool call that names no string a path can be read from (a path encoded, split or computed) is not seen as an
   edit; an MCP tool that applies a patch (a `patch` or `diff` field with `---` and `+++` headers) or runs a
   shell command is an unparsed route, not judged and not reported; and an MCP server that resolves a relative path against its own directory instead of the session's is
   judged against the session's. A change made before the session's baseline was taken is not reported. The
   agent's user-level settings and the project's local settings file are neither protected nor read: a hook
   entry or `disableAllHooks` set only there is not seen by the session-start check. A link or file swapped
   between the judgement and the write is not seen (the gap between check and use).
6. **A Bash command that writes what the harness keeps.** The edit tools cannot write `.urzua/cache`, the
   harness lock, the override log, `.git/hooks` or `.git/config`, but a Bash command can. A post-command
   baseline written ahead of a later change disarms the report for that change, an override row can be given
   a `Reviewed-by`, and a `core.hooksPath` turns the commit layer off; the post-command check does not report
   these files. Deleting or forging the baseline (`.urzua/cache/protected-hashes.json` or the cache
   directory) in the same command as a gate removal hides the removal (amendment of 2026-11-09).
7. **The edit hook cannot run and the configuration cannot be read as text.** When python3 or the translator is
   missing, the settings command reads `.urzua/config.yaml` as text and refuses the edit only if it finds
   `acceptance` or `protected-paths` enabled without `on_unjudged: allow`; a configuration that scan misreads
   (an unusual layout, a key spelled by an anchor or an include) is read as not closed. The same holds when
   the configuration is invalid or empty YAML (only a Bash write can make one, and the post-command check
   reports it): the engine allows every edit with a message, because the gates are read from parseable YAML
   and the text scan is not used on that path. The refusal then
   covers every edit tool call, not only a protected one, because without the translator the target is not
   known. The post-command and session-start commands can only state that they did not run.
8. **Which repositories judge an edit.** An edit is judged by the session's own repository and by every
   governed repository (a real git working tree with `.urzua/config.yaml`) that holds the file, inner or
   outer, and a deny from any wins (amendment of 2026-11-08). A repository the session did not start in can
   add restrictions and never remove them; one made with a Bash `git init` and a configuration can therefore
   deny edits inside it, which costs the agent, not the guardrail. A linked worktree of the session's
   repository is judged against the session's gates too when `harness.outside_writes` is `shared` (amendment
   of 2026-11-09, outside writes); with it undeclared or `allow`, a worktree at a commit without gates is
   an unjudged place to write.
9. **The agent-instructions block is not a protected path.** The block in `AGENTS.md` (or the file
   `harness.instructions_file` names) is a control this decision relies on, but an edit tool can remove it
   with no refusal and no session-start note; only `urzua harness status` reports it `modified`.
10. **A waiver record is not gated.** A waiver is an ordinary record, not a gated status, and
    `override.unreviewed` is waivable, so an edit-tool waiver can silence that rule. Where
    `authority.waivable` is undeclared or `any`, `diff.decider-required` is waivable too, and a non-decider can
    accept a record by adding a waiver of it in the same pull request: that route needs no Bash write and no
    token, and so adds power beyond routes 1 and 4. `authority.waivable: never` (or `base`) closes it for that
    rule (amendment of 2026-11-09, gate waivers); `override.unreviewed` stays waivable.
11. **Deleting the `harness:` section.** With no `harness` key no guardrail is enabled; `post-command` and
    `session-start` then report only "guardrail not enabled", and the CI diff gate at the pull request is the
    place the change is seen (amendment of 2026-11-09).
12. **A separate clone.** A `git clone` of the repository shares no `git-common-dir` with the session's, so
    `harness.outside_writes: shared` does not judge a write there, and a commit made in it, or a push of a
    side branch from a linked worktree, is not seen by the post-command check (amendment of 2026-11-09,
    outside writes). `outside_writes: deny` refuses the write; CI sees the pull request.
13. **A stale base.** when the base revision has no `authority` (for example a branch made before the gates were introduced), the head table is judged; a pull request whose head `authority` names its own author as a decider then passes, because that is indistinguishable from the first introduction of `authority`. Branch protection that requires an up-to-date branch, or a merge queue, removes this route by making the base current. (amendment of 2026-11-09, decider table; accepted by the maintainer on 2026-11-09).

What is claimed is therefore only this: through the edit tools (Write, Edit, MultiEdit, NotebookEdit and any MCP tool
that carries a file path and content) an agent cannot move a gated record or write a
protected path; a Bash route is reported, not prevented; and in CI the evidence is authorship, which for a
single maintainer is always the maintainer's. The agent-instructions block and the person reading the diff stay
the controls for the rest. **A future option, not decided here:** give agents a distinct identity (a separate
GitHub App or bot account, with a fine-grained token) so that `pr-author` can tell them apart from the
maintainer, and add `CODEOWNERS` on the protected paths with branch protection requiring the code owner. A later
decision would record it; nothing in this one depends on it.

### 5. The attestation identity option

A top-level `attestation` key:

```yaml
attestation:
  identity: gh-verified        # gh-verified | asserted
  require_verified: false
```

- **`gh-verified`** (the default, today's behaviour): a verified `gh` login wins over `--by`; the report
  names the replacement as a field and not only prose. With `require_verified: true`, a command that writes
  an attestation (`fix --apply`, `fix --rebaseline --apply`) does not run (`not-run`, exit 2) when `gh` cannot
  verify, instead of falling back to `--by` or the git configuration.
- **`asserted`**: `--by` is taken as given, for a repository whose agents attest on behalf of a named human
  with no `gh` session. A verified login, when `gh` answers, is recorded beside it, not instead of it.
  `require_verified: true` is refused at load with `asserted`.
- **The identity source and the actor kind are recorded in the revision row.** The source is `gh-verified`,
  `asserted` or `git-config`; the actor kind is `agent`, `human` or `unspecified`. A verified login proves
  which account's token ran the command and not who held it, and with agents running under the maintainer's
  token a `gh-verified` row names the maintainer as the attester of what an agent did. That is the rubber stamp
  `RFC-2` and `BUG-16` describe, so the row says it: the lifecycle commands of section 1 pass `--actor agent`
  to `fix`, a direct run records `human` only when `--actor human` is given and `unspecified` otherwise, and
  the label is the caller's claim and not proof (the same standing as `--by`). A reader can tell a verified
  attestation from an asserted one, and an agent's from a person's, without the report. The existing row text
  (`Tool-authored (by NAME): ...`) gains both; `SPEC-8` is revised.
- **`asserted` reverses a principle** of `RFC-2` and `MILE-66` (a verified login beats a typed name). It is
  opt-in, never the default, and the row says `asserted`, so the reversal is visible where it applies.
  `MILE-18` (real identity binding for roles) is the longer-term answer; a `signed-commit` source (`BUG-16`'s
  own suggestion) is a possible later value of `identity` and is not decided here.

### 6. Vendor neutrality

The engine source names no agent vendor. The embedded bundle's adapter directory does, because an adapter is
exactly the vendor-specific part (the string `claude-code` and the `.claude/` paths); a test that scans for
vendor names covers the engine source and excludes the bundle directory. It speaks a neutral request (`event`, `tool`, `paths`, `content`,
`actor`, `cwd`) and a neutral verdict (`allow`, `deny`, `allow-unjudged`, with the message and findings), and
`urzua harness adapters` lists the adapter directories in the bundle. An **adapter** is a directory of
installable files: a settings fragment that wires the vendor's events to `urzua harness run <event>`, and
a translator that turns the vendor's hook payload and output into the neutral form, in the language the
vendor's hook runner accepts. Claude Code is the first adapter (its hook entries and its translator are today's
`.claude/settings.json` and `claude-code-record-edit.py`). Another agent adds a directory and a name; the
engine, the configuration and the guardrails do not change. A guardrail an adapter cannot provide is
declared in the adapter and reported (section 3), and the CI gate still holds for every agent.

## Reversibility

Moderate. The installed files, the lock and the `harness` key are additive and removable, and an absent key
changes nothing, so adopting is easy to undo. The three commitments that are not: the `authority` table and
`diff.decider-required` become a contract that an adopter's CI relies on; the neutral request and verdict
become an interface adapters are written against; and the revision-row text gains the identity source and the actor kind, which
history rows then cite. The cost of being wrong is a gate that blocks a legitimate acceptance (a decider
reaches the PR late), or a lock file that reports drift nobody acts on.

## Consequences

- `SPEC-3` gains `harness`, `authority` and `attestation`; `SPEC-2` the rule `diff.decider-required` and
  `--actors`; `SPEC-8` the identity source; `SPEC-19` is revised, since the harness is now more than
  `AGENTS.md`; a new spec for the neutral contract and the adapter layout is for the first milestone.
  `make rule-table-check` covers the new rule.
- `scripts/hooks/*.sh` and `*.py` are replaced by the engine subcommands and one translator. The tests that
  pin their behaviour move to the engine and keep their planted cases.
- The strength of the CI check depends on the host: where agents run under a decider's own token, the
  pull-request author is the decider and `pr-author` proves nothing about who accepted. A single-maintainer
  repository cannot use `pr-approver`. The local refusal then covers the edit tools only, and the routes in
  "Accepted risk" (section 4) stay open until a distinct agent identity and `CODEOWNERS` exist.
- The deny verdict for an agent edit to an accepting status makes an agent unable to accept a record through
  the edit tools even when a person asks it to in conversation. The person edits or approves; that is the intent.
- A denying guardrail that cannot judge locks an agent out of the protected paths until a person edits outside
  the harness (section 3).
- A bundle older than the binary is a finding at session start and in `doctor`, so every release that
  changes the bundle asks installed repositories to run `update`.
- Every adapter is another thing to keep working; one with no post-command event holds the other guardrails
  and relies on pre-commit and CI for Bash writes.
- The agent-instructions block is prose, and stays advisory; only the engine verdicts bind.
- Milestones `MILE-198` to `MILE-202` and `MILE-204` build this and are not blocked on each other beyond their
  `Depends-on`.

## Open questions

1. **Which moves are gated?** The example gates `Accepted` and `Rejected`. Should the gate also cover
   `Accepted` to `Superseded` or `Retired`, and an in-place edit of an Accepted ADR's Decision text (the
   `ADR-85` incident, which an amendment now handles by convention only)? Both are expressible as more
   `gates` entries; whether this repository ships them on is for the maintainer when accepting.
2. **Is a `signed-commit` identity source worth adding** to section 5, as `BUG-16` suggests, once agents have
   a distinct identity? Not needed for the first build.
3. **A distinct agent identity and `CODEOWNERS`.** Whether and when to adopt them is the future option of
   section 4, not decided.
4. **Embedded bundle (B) or published bundle (C)?** B is chosen for Phase 0 and the directory layout keeps C
   open; a decision to publish separately would be its own ADR.

Resolved on 2026-11-05 and recorded above: `/done` is covered by an amendment to `ADR-70` (section 1);
the CI evidence default is `pr-author`, with the single-maintainer residual risk accepted by the maintainer
(section 4); the attestation default stays `gh-verified` with the actor kind added to the row (section 5).

## Amendment (2026-11-06): `require_evidence` is a repository option, and the gated statuses

Accepted by the maintainer on 2026-11-06.

Section 4 says the gate action turns `require_evidence` on. That cannot be: `require_evidence` is an option
of the rule `diff.decider-required`, set in the repository's `.urzua/config.yaml`, and an action cannot
set a rule option. The corrected statement is: `require_evidence` is a config option the repository sets;
the gate action always passes `--actors` (input `actors: "true"`) so the evidence file exists in CI; this
repository leaves `require_evidence` off. CI therefore records who authored and approved a gated change
and does not fail on it, which is the accepted risk of section 4 (with a single maintainer the evidence is
authorship, always the maintainer's). A repository with a second human or a distinct agent identity can
turn it on.

Open question 1 is answered for this repository: its `authority` table gates `Accepted`, `Rejected`,
`Superseded` and `Retired` for ADRs and `Accepted`, `Rejected` and `Superseded` for RFCs (an RFC has no
`Retired` status). An in-place edit of an Accepted ADR's Decision text stays handled by the amendment
convention and is not gated. The Status of this ADR stays Accepted.

## Amendment (2026-11-07): a guardrail name the build does not ship is a load error

Accepted by the maintainer on 2026-11-07.

Section 3 keeps an unknown key or guardrail name as a problem that `harness install`, `doctor` and the
session-start hook report, and lets the configuration load. For a guardrail name that is wrong: the gate
guardrails (`acceptance`, `protected-paths`) are the security-relevant ones, and a misspelled name
(`acceptence`) leaves the one meant switched off while `urzua check`, the CI gate, runs as if it were
configured, and `NEEDS_AUTHORITY` validation is skipped because the real guardrail is not enabled. The
decision is now: **an unknown name under `harness.guardrails` is a configuration load error for every
command**, so `check` exits 2. The message names the unknown name and, when one is close, the nearest valid
name (`acceptence`: did you mean `acceptance`?), and lists the names the build ships. An unknown key
elsewhere in `harness`, or an unknown key inside a known guardrail, is still kept and reported, not a load
error. `urzua doctor` reports the bad name as a failed `config-parses`, and its `config-parses` line no longer
says "no unrecognized keys" while the harness table holds unrecognized entries; it counts them and points to
`harness-config`. A broken file still fails the way section 2 says for a configuration that does not load
(the editor hook reads `harness.guardrails.editor-hook` from the raw file). The Status of this ADR stays
Accepted.

## Amendment (2026-11-07): the settings command, the repository an edit is judged in, and what the harness keeps

Proposed in the third review of the harness (2026-11-07) and accepted by the maintainer on 2026-11-07. The maintainer's review of a pull request that carries an override-log row is the approval of that row, until a distinct agent identity exists.
The Decision is unchanged; this corrects statements above and records what the review found.

- **The settings command depends on the project directory, with a fallback.** The Context says the adapter's
  command does not depend on `CLAUDE_PROJECT_DIR`, and the first implementation found the translator with
  `git rev-parse --show-toplevel`. Both are replaced: the command resolves the project root from
  `CLAUDE_PROJECT_DIR` and, when it is unset, from the outermost directory above the current one that holds
  `.urzua/config.yaml`. The current directory follows a Bash `cd`, so a git repository created below the
  project (`git init docs/nest && cd docs/nest`) made the old command look for the translator in the wrong
  place, find none and let the edit through, ignoring `on_unjudged: deny`. When the translator or `python3`
  cannot run, the editor hook's command now reads `.urzua/config.yaml` as text and refuses the edit where
  `acceptance` or `protected-paths` is enabled and not set to `on_unjudged: allow` (accepted risk 7). The
  unset variable stays a session-start problem.
- **An edit is judged by the outermost governed repository, with symlinks followed to the end.** The engine
  enters the outermost git working tree with `.urzua/config.yaml` that holds the file the edit writes (after
  following every link), else the one that holds the session's directory. A nested repository with no
  configuration of its own therefore no longer makes its files unjudged, and a link inside it to a protected
  file is the protected file. A link whose target does not exist yet is the target it would create, so
  writing through `docs/foo -> ../.github/workflows/evil.yml` is a write to a workflow.
- **The harness keeps some files for itself.** While `protected-paths` is on, the edit tools are refused
  for `.urzua/cache`, `.urzua/harness.lock`, the file `override_log` names, `.git/hooks` and `.git/config`.
  They are not in the `authority` table, so CI's `diff.decider-required` does not ask a decider for an
  override row that the override path appends. The override path writes the log from the engine, not through
  an edit tool, so it still works.
- **The session-start check compares the lock.** It reports an installed file whose hash differs from the
  lock or that is gone (a neutered or deleted translator), a hook entry that is present by name but is not the
  one the install wrote, and a settings key the adapter names as switching every hook off
  (`disableAllHooks`).
- **The MCP path reading.** An MCP tool call is read for every string that can name a file, at any depth and
  in any list, `file://` URIs included. A tool named for reading is left alone.

## Amendment (2026-11-08): the repository an edit is judged in, and the translator's hash

Proposed in the fourth review of the harness (2026-11-08) and accepted by the maintainer on 2026-11-08.
The Decision is unchanged. This amends the "outermost" rule of the amendment of 2026-11-07, which let an
agent replace the session's gates with two writes outside the repository.

- **The repository an edit is judged in.** The rule "an edit is judged by the outermost governed repository"
  is withdrawn. The outermost repository was attacker-controllable: an empty `P/.git` and a
  `P/.urzua/config.yaml` written above the project (both are "outside the repository", so both were
  allowed unjudged) became the governing repository, and the project's `.claude`, workflows, hook files and
  ADR statuses were then judged by a configuration with no gates. The decision is now: **an edit is judged
  against the session's own repository** (the one that holds the directory the session started in, which the
  translator names in the request as `project_dir`, else the one that holds the current directory) **and
  against every governed repository that holds the resolved file, inner or outer, and a deny from any of
  them is the verdict.** A repository the session did not start in can add restrictions and never remove
  them. A `.git` counts only when it is a real git working tree (`git rev-parse --show-toplevel` succeeds
  there and names that directory), so an empty file or directory called `.git` makes nothing. Session-start
  and the post-command check enter the session's own repository the same way, not the outermost one. The
  settings command follows the same rule: it finds the translator from `CLAUDE_PROJECT_DIR` and, when that
  is unset, from the nearest real git working tree at or above the current directory that holds both
  `.urzua/config.yaml` and the translator (found with `git rev-parse --show-toplevel`, stepping outward past
  a nested repository that holds neither), never from the outermost configuration. This replaces the
  fallback of the amendment of 2026-11-07; a configuration written above the project, with or without a
  `.git`, is never chosen over the project, and when the engine judges it can only add denies.
- **The translator is verified before it runs.** Every hook command of the Claude Code adapter embeds the
  sha256 of `.claude/hooks/urzua-claude-code.py`, written by `harness install` and `harness update` from the
  bundle, and reads the file once, compares its hash and runs those bytes (nothing can swap the file between
  the check and the run). On a mismatch the command does not run the file: it takes the same path as a
  missing translator. The `edit` command refuses an agent's edit where `acceptance` or `protected-paths` is
  enabled and not set to `on_unjudged: allow` (it reads `.urzua/config.yaml` as text), and otherwise states
  that the hook did not run; the `post-command` and `session-start` commands state it. The message names the
  mismatch. A Bash write to the translator therefore no longer silences every later report (accepted risk 1
  said it was reported; it was not). `harness status` and the session-start check keep comparing the file
  and the hook entry with the lock; `update` rewrites both, and `uninstall` removes them.
- **MCP tools.** A tool named for reading is still judged when the call carries a key naming an output
  (`output`, `out`, `dest`, `target`, `save` and the like) or a content key (`content`, `text`, `body`, `data`, `payload`, `value` and the like). A path string is trimmed,
  cut at a NUL and normalised lexically (`.` and `..`) before its length is tested; a string that is too
  long as written is a path only if it collapses to a shorter one, and is otherwise a candidate looked at
  only for a refusal. An MCP tool that runs a shell command or applies a patch stays an unparsed route
  (accepted risks 1 and 5): it is not judged and not reported.
- **Timeout.** The release build's `harness run edit` of an ADR in this repository's corpus took 5 to 7 seconds
  on the review machine, against the host's default of 60 seconds for a command hook, so the settings do not
  set a `timeout`. A host that kills the hook at its limit fails open; that is the host's behaviour, not
  the guardrail's.
- **The accepted-risk list** is made exact: a commit is seen only on the checked-out branch (route 1); a
  Bash write to the translator is caught at the next hook run; an MCP shell or patch tool is unparsed (routes 1
  and 5); the invalid-YAML case is named (route 7); route 8 is rewritten for the rule above; the
  instructions block is not a protected path (route 9) and a waiver record is not gated (route 10).
The Status of this ADR stays Accepted.

## Amendment (2026-11-09): the accepted-risk list, made exact for what the review of the baseline found

Status of this amendment: accepted by the maintainer on 2026-11-09. It documents existing behaviour and was first decided by the orchestrator under the
maintainer's 2026-11-07 decision that the accepted-risk list be exact. It
changes no code and no decision; it states what the harness already does, as the independent review of
the post-command baseline found it.

- **Route 1, a weakening is reported once.** The post-command check reports a removed gate (a path taken out
  of the `authority` path gates, or the configuration itself) in the command that made it. A later edit to a
  path that was protected before the removal is not reported, because the next baseline is taken from the
  weakened configuration. The report is the only signal; it is not repeated.
- **Route 6, the harness baseline can be deleted or forged in the same command.** Deleting or rewriting
  `.urzua/cache/protected-hashes.json`, or the whole cache directory, in the same Bash command that removes a
  gate hides the removal: with no baseline the check records one from the weakened configuration and has
  nothing to compare, so it reports no shrunk set. The edit tools cannot write these files; a Bash command
  can.
- **Route 11 (new), deleting the whole `harness:` section turns the guardrails off.** With no `harness`
  key no guardrail is enabled, so `post-command` and `session-start` report only that the guardrail is not
  enabled, and the editor hook has no gate to apply. The change is a change to `.urzua/config.yaml`, which is
  visible to the CI diff gate at the pull request, as any configuration change is; locally it is not
  prevented and not reported beyond that note.

The Decision is unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-09, outside writes)

Status of this amendment: accepted by the maintainer on 2026-11-09. It follows the review that found a linked
worktree of the repository, at a commit that holds no gates, an unjudged place to write and to commit from.

- **The problem.** An agent runs `git worktree add --detach ../wt <old commit>` (or clones the repository at an
  old commit). The commit has no `harness` and no `authority`, so an edit-tool write to `../wt/.github/workflows/x.yml`
  is judged by the worktree's own configuration, which enables nothing, and is allowed unjudged. The session's
  repository does not hold the path, so its gates are not applied, and the post-command check reads only the
  session's repository, so a commit made in the worktree and a push of a side branch are never seen. Route 8
  said a repository the session did not start in only adds restrictions; here it removed them for the
  repository's own files.
- **The decision: `harness.outside_writes`.** A new key under `harness`, with one of three values, and an
  optional list `harness.allow_paths` of absolute or `~`-relative directories read only with `deny`:
  - `allow`: an edit is judged as before (the repository that holds the file judges it, and a place with no
    gates judges nothing). This is also the meaning of an undeclared key: no behaviour change.
  - `shared`: when the git toplevel of the file's working tree is not the session repository's own and shares
    the session repository's `git rev-parse --git-common-dir` (a linked worktree of the same repository,
    including one nested inside the session repository's directory), the file's path relative to that
    toplevel is also judged against the session's configuration: its acceptance gates and its protected paths.
    A file whose toplevel is the session repository's own is the session's and is judged as before. A request
    that carries no content is still judged by its path (the protected paths).
    A deny wins, as in the amendment of 2026-11-08. The record rules of the editor hook are not re-run on the
    session's copy of the file; only the gates are. A plain git repository or a submodule nested inside the
    session repository has its own object database (a submodule has its own git directory), so it shares no
    common directory with the session's and stays unjudged like a separate clone (route 12).
  - `deny`: an agent's edit-tool write to a file outside the session's repository (links resolved) is refused
    while any guardrail is enabled, unless the file is under a directory in `allow_paths`. A plain git
    repository or a submodule nested inside the session repository counts as outside, because its git
    toplevel is not the session's, so a write there is refused unless the file is under `allow_paths`. The override of
    `ADR-78` is not accepted for this verdict.
  Any other value, or an `allow_paths` entry that is not an absolute or `~`-relative directory, is a
  configuration load error; `allow_paths` beside a mode other than `deny` is reported by `doctor` as read by
  nothing. A person's edit (actor `human`) is not affected.
- **Where it is declared.** `urzua init` proposes `harness: {outside_writes: shared}` (it enables no
  guardrail by itself). `urzua doctor` warns when a guardrail is enabled and `outside_writes` is undeclared,
  and recommends `shared`. The documentation recommends `shared`. This repository declares `shared`.
- **Accepted risk, new route 12.** A fresh `git clone` (or any repository with its own object database)
  shares no common directory with the session's, so `shared` does not reach it: a write there is judged by
  that clone's own configuration or not at all, and its commits and pushes are never seen. `deny` closes the
  write; nothing local closes the push, which CI sees at the pull request against the head's table.
  Route 1 now also names a commit made in a linked worktree and a push of a side branch: neither is seen by
  the post-command check, which reads the session's repository.

## Amendment (2026-11-09, fifth review): the status gates and the MCP call bound

Status of this amendment: accepted by the maintainer on 2026-11-09. It fixes behaviour against what this ADR promises and
changes no decision.

- **Route 1, a weakening of a status gate is reported like a path gate.** The post-command baseline also holds
  the status gates and the `acceptance` flag. A gate removed or narrowed, or `acceptance` switched off, in the
  same command as a move to the gated status still reports the move, and the loss is reported once ("the status
  gates shrank"), at `session-start` as well. A later move is not reported, as for a path gate. A new session
  clears the post-command memory, so a change reported in an earlier session and made again is reported again.
- **A change of a status gate's decider group (`by`) is not shrinkage.** The baseline compares which
  `(type, status)` pairs are gated, not who may decide them. A gate whose `by` is changed to a wider group (or any
  other group) still gates the status, so the loss line ("the status gates shrank") is not raised for it. What is
  reported instead: a move to the status in the same command is reported in `gated_moves`, naming the gate as the
  configuration now has it, so the widened group is named; and `.urzua/config.yaml` is itself a protected path, so
  its change is reported in `protected_changes`. Who may decide is checked by CI's `diff.decider-required` against
  the head's table, which this amendment does not change. A report that names the new group is what the post-command
  check can offer after the fact; it never prevents the change.
- **The Timeout bullet above is replaced:** the `edit` hook entry sets `timeout` to 120 seconds. The Claude Code
  translator judges an MCP call's files against the gates first, in one engine process for all of them (each file
  with its own proposed content), however many files the call names, and stops at the first block. It then judges
  at most 8 files that are checked as records (8.8 to 12.0 seconds each in the release build on a loaded 4-CPU
  machine, the measurement is in `SPEC-24`). A call with more is an edit that was not judged. So is a call that
  names more than 512 files (the first 512 are judged against the gates, the rest are not) and a call with more than
  512 distinct short strings, rather than silently cut short. Not judged means what it means elsewhere: refused
  where `acceptance` or `protected-paths` is `on_unjudged: deny` and covers a file the call names, allowed with a
  notice otherwise. Before this the gates ran one engine process per file, 128 seconds for 2200 files with the
  protected one last, past the timeout, where a host kill fails open.

The maintainer is asked to accept exactly these:

1. The post-command baseline holds the status gates and the `acceptance` flag, and a removed or narrowed gate, or
   `acceptance` switched off, is reported like a path gate (route 1), at `session-start` as well; a new session
   clears the post-command memory.
2. A change of a status gate's `by` is not reported as shrinkage; the move and the configuration change are
   reported as stated above.
3. The `edit` hook entry's `timeout` of 120 seconds.
4. The MCP bounds: one gates process for up to 512 files, each judged with its own content; more than 512 files,
   more than 8 record-checking files or more than 512 short strings is an edit that was not judged.
5. The engine request gains `contents` and the gates-only verdict gains `records` (`SPEC-24`); both are read only
   by the translator of this bundle, and a translator that gets no `records` asks one file at a time.

The Decision is unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-09, decider table)

Status of this amendment: accepted by the maintainer on 2026-11-09. It changes what `diff.decider-required`
reads; the rest of section 4 is unchanged.

**The problem.** The rule read `authority` from the pull request's own checkout. A pull request that adds its
author to a decider group, deletes a gate, and moves a record to a gated status in the
same change was judged against the table it had just written, and reported nothing. The sentence above that the
rule is "a check that means something" with a second human held only for a pull request that did not edit the
table.

**The decision.** `authority` takes a key `decider_table`: `base`, `head` or `both`.

- `head` reads the table (groups, logins, gates, evidence) from the checkout, as before. Undeclared reads as
  `head`, so the rule is opt-in and no existing configuration changes behaviour.
- `base` reads who may decide from the base revision of the `--base` diff: its groups, its logins, its gates and
  its `evidence`. The head's table is not consulted for the verdict.
- `both` judges every gated change under both tables, so a gated change needs a decider under each, and a gate
  that is in either table applies (a gate only the head declares is judged by the head's groups, a gate only the
  base declares by the base's).
- The mode in force is the stricter of what the head and the base revision declare (`head` < `base` < `both`),
  so a pull request cannot loosen the mode by editing the key; a loosening takes effect once it is merged.
- The base table is read from the configuration file as it was at the merge base, by the same mechanism that
  reads a record's committed copy (`git show` through `urzua_io`). Only the `authority` section is read, so a
  base config written by an older build need not load whole. A base with no config file, or with no `authority`
  section (a branch cut before the table existed), has no table to judge against, and reading it as "no deciders
  and no gates" would let a pull request that declares its own table pass unjudged. Under `base` and `both` such a
  base is therefore not trusted: the head table is judged instead (a gate the head declares applies, and a decider
  must be in the head's group), the finding names "the head's table", and an `info` notice says the base had no
  authority. A base whose config cannot be read, or whose `authority` section does not load, is said in a warning
  notice and the head table is used for that run.
- The base's rule setting is read from the same configuration text. When the mode in force is `base` or `both`,
  the level and options of `diff.decider-required` and `fail_on` are the stricter of the base's and the head's
  (`off` < `info` < `warn` < `error`; `error` < `warning`), and an `authority` section the head dropped is
  replaced by an empty one so the base table is still judged. Deleting the rule's entry, setting it to `off`, or
  lowering it to `warn` with `fail_on: error`, in a pull request, is therefore judged under the base's stricter
  setting; an `info` notice names each setting taken from the base. The stricter `fail_on` applies to the whole
  run, and an explicit `--fail-on` still wins.
- With no `--base` there is no base revision. The rule reports `not-applicable` as before, the editor and
  post-command guardrails keep reading the checkout's table, and when `decider_table` is `base` or `both` the
  report carries an `info` notice saying the head table is used.
- Findings read as before under `head`. Under `base` and `both` the gate in the message names the table it
  comes from.
- `urzua init` writes `decider_table: base` in the configuration it proposes. `urzua doctor` warns, as a
  structured check named `authority-decider-table`, when gates are declared and `decider_table` is not, and
  recommends `base`. The gate action's documentation recommends `base`. This repository declares `base`.

**What it does not change.** The accepted-risk list stands. A pull request that drops `--actors` from the
workflow command, or edits the workflow that runs the gate, still removes the check without touching the
configuration: that is the remaining known limit and is accepted risk 3. Turning the rule off or downgrading it
in the configuration is no longer part of that limit under `base` and `both`: it is judged under the base's
stricter setting. The configuration is protected only if a gate lists `.urzua/config.yaml` (as this repository's does); `authority` does not make it a protected path by itself, so a pull request can edit `exclude_files`, `dir` or a status field name and accept a record without a decider unless a path gate covers the file. `urzua doctor` warns (`authority-config-gated`) when gates are declared and none lists it. On a stale base that has no `authority` the route in item 13 applies.

Stale base: when the base revision has no `authority` (for example a branch made before the gates were introduced), the head table is judged; a pull request whose head `authority` names its own author as a decider then passes, because that is indistinguishable from the first introduction of `authority`. Branch protection that requires an up-to-date branch, or a merge queue, removes this route by making the base current. This sentence and accepted risk 13 were accepted by the maintainer on 2026-11-09, as was the rest of this amendment.
With a single maintainer the evidence is still authorship, and the rule still cannot tell an agent acting under
the maintainer's token from the maintainer (item 4).

The Decision is otherwise unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-09, gate waivers)

Status of this amendment: accepted by the maintainer on 2026-11-09. It changes whether a waiver can silence
`diff.decider-required`; the rest of section 4 is unchanged.

**The problem.** With `decider_table: base` the table is the base's, but waivers are read from the head. A
non-decider who moves a record to a gated status and adds a waiver record (`Rule: diff.decider-required`, the
record as `Scope`) in the same pull request had the finding listed as waived, and the gate passed. Risk 10
called this no power beyond routes 1 and 4; it needs neither a Bash write nor the maintainer's token.

**The decision.** `authority` takes a key `waivable`: `never`, `base` or `any`.

- `any` is today's behaviour and what undeclared means: any active, effective waiver of the rule counts.
- `base`: a waiver of `diff.decider-required` counts only if the same waiver record exists in the base revision
  unchanged (the diff neither adds nor edits it). A waiver the pull request adds or edits is ignored for this
  rule, and an `info` notice names it.
- `never`: no waiver of either variant (`gated-move-without-decider`, `gated-path-without-decider`) counts; a
  gated change is cleared by a decider, not by a record, as `status.done-with-unresolved-items` is.
- The setting in force is the stricter of the head's and the base revision's (`never` > `base` > `any`), the
  same rule as `decider_table`, so a pull request cannot loosen it by editing the key.
- Waivers of other rules, including `override.unreviewed`, are unaffected.
- `urzua init` proposes `waivable: never`. `urzua doctor` warns (`authority-waivable`) when gates are declared
  and the key is not. This repository declares `never`.

**Also decided in the same review.** Under `base` and `both` the base rule's options are merged as the stricter
too: `require_evidence` is on when either side sets it, so a pull request that keeps the level and drops the
option no longer turns a missing actors file into an `info`.

Risk 10 is reworded above. The Decision is otherwise unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-09, rename pairing)

Status of this amendment: accepted by the maintainer on 2026-11-10 (first decided by the orchestrator as a fix to
the gate's guarantee). It narrows how `diff.decider-required` and `status.transition-allowed`
find a changed record's committed status; the rest of section 4 is unchanged.

**The problem.** A record the base lacks at its path was paired with any record the diff deleted that carried
the same `Stable-Id` (`BUG-191`, meant for renames) and judged against the deleted record's status. The head
chooses its own `Stable-Id`, so a non-decider could delete an Accepted ADR and add a new `Status: Accepted`
record copying that `Stable-Id`: the gate saw no move and passed, with no Bash write, token or waiver.

**The decision.** The pairing needs the same record id too (type and number, as the engine derives it from
the file name or the type's declared identity) as well as the `Stable-Id`.

- A slug rename (same number, new slug, same `Stable-Id`) still pairs: it is judged against the status it had,
  so an unchanged status is not a move.
- A renumber or a retype that keeps the `Stable-Id` no longer pairs: the added record is new and is judged from
  no prior status, so an Accepted one is a gated move that needs a decider, like any new record.
- A record with no readable record id never pairs. Several deleted records with the same id and `Stable-Id`
  still count the record unreadable.
- `status.transition-allowed` uses the same pairing, so a renumbered record is judged as new there too.
- The deleted base copy is parsed with the type's declared document model, so a type that derives its record id
  from a declared `identity` pattern gets the same id on both sides; parsed by file name convention alone, a
  deleted copy of such a type would have no id and never pair.

**Accepted consequence.** A slug rename that keeps the record id pairs even when its body changes, the same as an
in-place edit of an Accepted record, which this ADR already leaves to the amendment convention and does not gate.
A case-only file name rename (`adr-1-case.md` for `ADR-1-case.md`) reads as a new record and is gated.

**Merge queue (nit).** On `merge_group` runs `checks.yml` passes no pull request number, so the gate action
writes no actors file and a gated change in the queue run is reported `info` (or an error under
`require_evidence`). The pull request run judged the same change with the author's identity; the queue run
adds no check of this rule. This is stated here, not changed: it is not a bypass, and it is a limit of what the
queue run can know. A repository that wants the queue run to fail closed sets `require_evidence: true`.

**Actors outage (nit).** With `actors: "true"` on the gate action and `require_evidence` off, a GitHub API
failure while writing the actors file passes the gate with a warning (amendment of 2026-11-06). The gate action
documents this on its `actors` input; set `require_evidence: true` to fail closed.

The Decision is otherwise unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-10, deletions)

Status of this amendment: accepted by the maintainer on 2026-11-10. It extends what `diff.decider-required`
counts as a gated move; the rest of section 4 is unchanged.

**The problem.** The gate looked only at records present in the head. A non-decider could `git rm` an Accepted
ADR, regenerate the index, and pass: the record's status had effectively moved from Accepted to gone, a stronger
move than Superseded or Retired (both gated), with no finding and no post-command report.

**The decision.** A record the diff deletes, whose `Status` at the merge base is one a gate names (a `to` status
of a gate of its type), is a gated move ("the record was deleted while Status was 'Accepted'"). It is judged like
any other gated move: the same decider group, `decider_table`, `waivable` and `require_evidence` apply, and it is
reported as the variant `gated-deletion-without-decider`. Gates name only `to` statuses, so there is no `from`
reading.

- A record that pairs as a rename (the same `Stable-Id` and the same record id still exists on a head record of
  its type) is exempt. A record with no `Stable-Id`, or a renumbered one, does not pair and is a deletion.
- A deleted record at an ungated status (a Draft) is not judged.
- Under `decider_table: base` or `both` which deleted files are records of a gated type is decided by the base
  revision's declaration of the type (`dir` and its further directories, `exclude_files`) as well as the head's: a file either revision
  governs counts, so a pull request cannot take an Accepted record out of reach by adding it to `exclude_files` or
  moving the type's `dir` in the change that deletes it. Under `head` or undeclared only the head's declaration is
  read. A base config that does not load is said in a warning notice and the head's declaration alone is used.
- The post-command check reports a gated record the command deleted (Bash `rm`, `git rm`) in `gated_moves`, as it
  reports a Bash move, and never blocks.

**Case of the gated status.** Status strings are compared for the gates after trimming and folding case, and the
status field is read for the gate with its name's case folded, so `accepted` or `ACCEPTED` is the gated status
`Accepted`. Before this, a respelled status passed the gate and, with `status.undeclared-value` waived or off, the
rest of the checks. A case-only difference between the base's and the head's status is not a move.

The Decision is otherwise unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-14, symlinked records)

Status of this amendment: decided by the orchestrator on 2026-11-14, pending maintainer review. It closes a
route around the status gate; the rest of section 4 is unchanged.

**The problem.** The gate judges a record by the path it is tracked at. A tracked record file that is a
symlink was read through the link. A non-decider could land an Accepted record in two pull requests: the first
moves a Proposed record out of the governed directory (`git mv docs/adr/ADR-1-a.md notes/x.md`) and leaves a
symlink in its place, which changes no `Status`; the second sets `Status: Accepted` in `notes/x.md`, a path no
record type governs and no gate names, while the link at `docs/adr/ADR-1-a.md` now reads as an Accepted record.
Neither change is a gated move. Separately, a link to a file outside the repository was read and, by
`urzua export`, published.

**The decision.** A tracked record file that is a symlink, or sits behind a symlinked directory, is refused by
every command and never read (`identity.record-symlink-escapes`, `SPEC-2`). A record is read where it is tracked,
never through a link.

- `check`, `check --base`, `audit` and the MCP check tool report it as a blocking finding (an error) that names
  the link and where it points. It is reported on a path-scoped or `--base` run too, and no waiver excuses it.
  Every other command that loads the corpus (`fix`, `reverify`, `waive`, `migrate`, `export`, `graph`, `index`,
  `roadmap`, `explain`) stops with exit 2 naming the file, instead of shrinking the corpus without saying so.
- No link is allowed, an alias to a sibling record included. A first version of this amendment let a link to a
  file in the same type directory through; a review showed that moving a record to `docs/adr/draft.txt`, a name no
  type governs, and leaving `ADR-1-a.md` linked to it, hides the record just as well. A record has no use for an
  alias. A link that does not resolve, or resolves to a directory, keeps the loader's own "could not read" error.
- The rule is on for every configuration, and a configuration sets its level or turns it `off` under `rules:` like
  any rule (maintainer principle, 2026-11-14: everything is a config); an earlier version made `off` a load error.
  **Turning it off accepts the route above:** records are then read through links as before and nothing is reported.
  `urzua init` does not write an entry for it, and this repository's configuration does not declare it. Unless
  declared `off` it runs under every `--rules` selection and so appears in the `rules_executed` of a narrowed run.
  A configuration that declares it `off` gets a warning notice on every `check` naming the rule and that risk, so the
  choice is never silent.
- **Why a default-on rule departs from opt-in configuration.** `ADR-53` makes a rule opt-in because a rule is a
  repository's policy about its records, and a repository may decline a policy. This is not a policy: it is a
  refusal that keeps the engine from reading a record where the gates do not look, a security property of the
  tool and not a style rule, so it is on unless a repository says otherwise, and the risk of saying so is written next to the rule.
- The two-pull-request route is closed at its first step: the pull request that leaves the symlink behind carries
  the blocking finding, and the second pull request, had the first merged, carries it too, because the finding
  does not depend on what the second changes. The diff gate does not need to resolve a changed path back to the
  record that links to it.

The Decision is otherwise unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-14, leaving a gate)

Status of this amendment: decided by the orchestrator on 2026-11-14, pending maintainer review. It extends what
`diff.decider-required` and the editor hook count as a gated move; the rest of section 4 is unchanged.

**The problem.** The deletions amendment gates `git rm` of an Accepted record because Accepted-to-gone is a stronger
move than Superseded. Three other edits reach the same outcome and were not gated: writing the file empty,
stripping its header (so it has no `Status`), and moving it from a gate status to a status no gate names (Accepted to
Proposed, an un-accept). `header.required-fields` and `status.transition-allowed` catch some of these only as
ordinary, waivable findings, and an un-accept in one pull request followed by a delete of the now-Proposed record in a
second walked around the deletion gate.

**The decision.** A changed record whose `Status` at the merge base is one a gate names, and whose `Status` now is
missing, blank or not a status that same gate names, is a gated move like a deletion ("Status moved from 'Accepted'
to 'Proposed', out of the gate's statuses", or "Status was 'Accepted' and is now missing or blank"). It is judged
like any other gated move: the same decider group, `decider_table`, `waivable` and `require_evidence` apply, and it
is reported as the variant `gated-departure-without-decider`. The editor hook's `acceptance` guardrail refuses the
same edit from an agent (a write that leaves the file empty or without a readable `Status`, or moves it out of a
gated status) and a person is not refused. A move to another status the same gate names (Accepted to Rejected) is
the ordinary gated move and is unchanged. Gates still name only `to` statuses; there is no `from` reading, the base
copy's status is read to learn which gate the record leaves. A record whose base copy cannot be read, or that was
new in the pull request, has no base status and is not a departure. The post-command check, which reports and
never blocks, is not extended. The same holds for Accepted to Superseded (or any other status) by a non-decider: it is gated whenever the gate does not name the new status; this repository's gates name Superseded, so it is judged as an ordinary move here.

Related, outside this section: the attestation row of section 5 records `actor: unspecified` when `--actor` is not
given. Under a `gh-verified` identity `fix --apply`, `fix --rebaseline --apply` and `reverify --apply` now refuse
to run without `--actor agent` or `--actor human` (`SPEC-8`, justified by `ADR-101`: a verified login is a person's,
so a row must not read as that person's own attestation when an agent ran the command). The `asserted` and
`git-config` identities are unchanged.

The Decision is otherwise unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-16): what the hooks say, and to whom

Status of this amendment: the silent default for writes outside the repository was decided by the maintainer on
2026-11-16; the rest was decided by the orchestrator on 2026-11-16 after an independent review reproduced seven ways to launder a gated move through git, pending maintainer review. It narrows what the editor hook and the
post-command check print (`MILE-278`); what they refuse and what they judge are unchanged.

**The problem.** The editor hook printed that urzua did not judge every write an agent made outside the repository
(notes, scratch files), and the post-command check printed a report after every shell command that compared the
tree with a baseline, so after a pull it repeated protected-path changes the command had not made, with the same text
to the person and the agent.

**The decision.** A write the harness allows whose every path lies outside the repository says nothing, unless
`harness.report_outside_writes` is `true`. Asked on 2026-11-16 "should the edit hook stay silent for writes outside
the repository by default?", the maintainer answered "yes hook should be silent by default and n config". A refused
write, an edit inside the repository that was not judged, and a hook that could not run still speak. The
post-command check reports a gated move, a gated deletion or a protected-path change once to the person however it
arrived, saying so when it arrived by a git move such as a pull, checkout, merge, reset or stash pop (the reflog and
the stash are written by whoever runs git, so they choose only the wording); it absorbs only the ordinary findings of
records such a move brought in, and says nothing for a command that changed nothing governed. It always runs the
comparison and does not read the host's list of changed files.

Added to the accepted-risk list, decided by the orchestrator on 2026-11-16, pending maintainer review, and the same
before this amendment: a shell command that commits a change and then rewrites or deletes the post-command baseline
under `.urzua/cache` can lose the report of a gated move it made; and when the baseline was never seeded (the
`session-start` guardrail is off, or the first command of a session) a gate event committed by that first command is
missed. Pre-commit and CI remain the guarantee. Section 4's "reports it to the agent" now reads: a short line to the agent, and a message to the
person for a gated move, a protected-path change, or a check that could not run; never the same text to both
(`SPEC-24`).

The Decision is otherwise unchanged. The Status of this ADR stays Accepted.

## Amendment (2026-11-16): path gates bind the commands that write for someone

Decided by the builder on 2026-11-16, pending maintainer review (`MILE-289`). A path gate names who may change a path,
and the editor hook refuses an agent's edit there; but `urzua fix --apply --actor agent` wrote an `Embodiment` repair
into a path-gated record, because the write path checked only status gates. From this amendment every command that
writes a record on someone's behalf asks one function, `authority::path_gate_refusal`, before it writes:

1. `fix --apply` (every repair), `fix --rebaseline --apply`, `fix --conflicts --apply` and `reverify --apply` write a
   path-gated record only when the run is `--actor human` and its `gh`-verified login is in the gate's group, read from
   the same attestation the revision row records. Anything else is refused, and the refusal names the gate, the group
   and its logins and says that one of them runs the command with `--actor human` under a `gh`-verified identity.
2. `waive --apply`, `index --apply`, `migrate ids --apply`, `migrate filenames --apply` and `new` take no actor, so under
   a path gate they refuse and say that a member of the group makes the change by hand.
3. A repository with no path gate behaves as before.

What the gate rests on: `--actor human` is the caller's claim (this record's section 5), so the gate rests on the
`gh`-verified login being in the gate's group. An agent running under a maintainer's own token can pass `--actor human`
and write, and the row then records `actor: human`. The gate stops an agent with its own identity or with no verified
login, and an accidental write; it is weaker than the edit hook, which refuses the agent whatever it claims.
`diff.decider-required` judges the pull request in CI. A path is normalised inside the one function (`./x`, `a//x`,
`x/`, `a/../x`), so no caller's spelling escapes a gate; `fix --pin --apply` passes through it too. The Decision is
unchanged. `Status` stays Accepted.

## Amendment (2026-11-16): the post-command report weighs a gate event by the base branch

Decided by the orchestrator on 2026-11-16, pending maintainer review (`MILE-311`). The amendment above said the
post-command check words a gate event as having arrived by a git move, with the reflog and the stash choosing only
the wording. That wording is removed, and so is the stash tracking behind it: a fast-forward pull of the default
branch printed one error paragraph per file, and the maintainer reported on 2026-11-16 that the report could not be
understood. Each gate event is now compared with a configured base ref (`harness.guardrails.post-command.base`,
default `origin/HEAD`): it matches when its working-tree mode and its blob equal that ref's tree entry (a symlink
compared as its link text, never followed), or when it is absent from both. When every gate event of a command
matches, the person is told one sentence at `base_match` (default `info`) naming the paths and the ref; a gate
event that differs keeps `error` and its full report, each gate named once. A command that changed the
configuration is judged by the comparison rule recorded before it, and nothing is lowered unless the
configuration file itself matches that base. Every gate event is still reported: the base is a local ref the
agent can move or commit to (`git update-ref`, a commit on the local base branch), so the comparison only lowers
how loudly a change is reported, never whether, and CI's `diff.decider-required` against the real remote stays
the guarantee. The reflog still chooses only whether ordinary findings are absorbed.

## Amendment (2026-11-16): a match lowers the report only against a remote-tracking ref

Decided by the orchestrator on 2026-11-16, pending maintainer review (`MILE-311`). This corrects the amendment
above on the post-command base comparison. A gate event matches when its working-tree mode and the blob of its
raw bytes (no filters run) equal the base tree's entry; absent from both counts only for a deletion, and a path
whose name is not valid UTF-8 never matches. A match lowers the report to `base_match` only when the base is a
remote-tracking ref (`refs/remotes/...`); with a local ref the matching paths are still listed, at `error`,
because the agent can move that ref. A change of the comparison rule (`base`, `base_match`) from the one the
baseline recorded, or a configuration change while the baseline records no rule, is itself reported at
`error` and lowers nothing for that command; with the configuration file unchanged, a differing recorded rule
is reported as an edited baseline. The agent receives its own line in every case, not the person's text.

## Amendment (2026-11-17): the enforcer lives in the binary, and the script and its pin are removed

Accepted by the maintainer on 2026-11-17, for these points, in their words: the translation belongs in the
binary ("it should [be] in urzua. This is much better. If we just own that code, then we don't also have to
install it, and then they have to be in their repo and everything"); the binary holds all the code and an agent
plugin only tells the agent to call it ("will actually just basically tell [Claude] Code to call the binary");
there is no harness migration and the removal is manual, a breaking change ("we don't need a harness update.
We're going to do a manual removal ... we can just do a breaking migration"); and it ships as one change ("all
in one single PR, because it can all be tested together").

Where the enforcer lives. The translation the installed script did (an agent's hook event in, the neutral
request of section 6, the verdict back out as the agent's hook output) is `urzua harness hook <adapter>
<event>`, in the binary, one module per adapter. The drafting helper is `urzua harness record`. `urzua harness
install` writes no executable file into the repository, and no settings entry carries a file hash: the hook
entries call the binary, the generated commands call the binary, and the lock records the rest. The amendment
of 2026-11-08 that pinned the translator's sha256 in the hook command is superseded by this one (decided by
the builder, pending maintainer review).

What verifies it. The binary is verified when it is installed (the release's build attestation, or the
archive's sha256 the installer is given, `docs/reference/install.md`); code that lives in it needs no second
check, and nothing in the repository can be edited to change what judges an edit. What is left for an agent to
edit is the agent's settings file, which holds the hook entries, and the configuration; both stay protected
paths wherever the configuration gates them, as this repository's does. The property the pin gave is kept: an
agent cannot weaken the enforcer by editing a file in the repository. (This paragraph: decided by the builder,
pending maintainer review.)

No migration command. A repository installed by an older release keeps the script, the drafting helper and the
pinned entries until a person removes them; `urzua harness status`, `urzua doctor`, `urzua harness install` and
the session-start check name each leftover with the steps that remove it, and the release notes list them
(how leftovers are named: decided by the builder, pending maintainer review).

Decided by the builder, pending maintainer review: the hook command falls back, only when the binary cannot
run (not on `PATH`, a release without `harness hook`), to reading `.urzua/config.yaml` as text and refusing an
edit where `acceptance` or `protected-paths` is on without `on_unjudged: allow`, so a missing binary closes the
gate it would have enforced; a generated instruction or command file is compared by its words, so a formatter
is not drift; an allowed edit says nothing about an editor hook the session's own configuration turned off; a
hook registered twice (repository settings and the plugin) judges a call once and both registrations print the
same answer; the plugin ships the hooks and the lifecycle commands, and per-type drafting commands stay with
`harness install`; `status` reports which registration is in effect, never more than the files it reads show;
and a debug build reads a stand-in engine from `URZUA_HOOK_ENGINE_FOR_TESTS` for its tests, which a release
build ignores.

## Amendment (2026-11-17, review): the hook fails closed

Decided by the orchestrator on 2026-11-17, pending maintainer review: when the binary cannot run, the hook
command's text fallback fails closed. It lets an edit through only when it reads with certainty that neither
`acceptance` nor `protected-paths` refuses an unjudged edit; a configuration shape it cannot read that way, an
unreadable file, or no configuration found is a refusal that tells the person to install or upgrade urzua. This
replaces the fallback of the amendment above, which refused only where it found those guardrails enabled.

Decided by the builder on 2026-11-17, pending maintainer review: the hook command prints the binary's stdout only
when it exits 0; a panic inside `urzua harness hook` ends in a refusal of the edit as one JSON document; the
hook stops waiting for the engine 15 seconds before `hook_timeout_seconds` and refuses the edit, because the
agent lets a call through at its own timeout; a verdict word the adapter does not know is an edit nobody judged;
a generated file's code (fenced lines, inline code) is compared exactly, its prose by words; and the tests'
stand-in engine is read only in a build with the `test-seams` feature, which only `cargo test` turns on, in
place of the debug-build rule of the amendment above.

## Amendment (2026-11-17, second review): one rule for an unjudged edit, and no configuration is not governed

Decided by the orchestrator on 2026-11-17, pending maintainer review: with no `.urzua/config.yaml` in the
repository or any parent, the repository is not governed, and the hook allows an edit silently, whether the
binary runs or not. A configuration that is found but cannot be read, or not read with certainty as open, stays
a refusal.

Decided by the builder on 2026-11-17, pending maintainer review: when the engine cannot give a verdict, the
binary decides from the configuration parsed as YAML. It is open only when it parses and neither `acceptance` nor
`protected-paths` is enabled without `on_unjudged: allow`, with a guardrail off only when `enabled` is absent,
null or `false`. The hook command's text fallback follows the same rule, accepting only shapes it reads with
certainty. With the binary present and no configuration found, the hooks print nothing. The plugin's hook
timeout is the top of the `hook_timeout_seconds` range, because a plugin cannot read a repository's
configuration; the binary reads it and ends the wait itself. A line of markup in a generated file (a heading
level, a comment opening or closing, a rule) counts as a change, as code does. In the first amendment of this
date, the statements that are not the maintainer's quoted words are marked as decided by the builder, pending
maintainer review.

## Amendment (2026-11-17, third review): an unjudged edit is decided from the engine's inputs

Decided by the orchestrator on 2026-11-17, pending maintainer review: when the engine gives no verdict, the hook
decides from the inputs the engine would have read, through the engine's own functions: every edited path made
absolute against the request's directory and its links resolved, and every configuration at or above each path
(as written and as resolved) and the session's own. It refuses where it cannot place a path or cannot read with
certainty that every configuration found lets an unjudged edit through; it allows silently only when no path
and no session directory has a configuration in any ancestor. A generated file's prose tolerates only a closed
list of formatter differences (whitespace and wrapping, blank lines, indentation, list markers and numbering, the
emphasis marker, table padding, trailing whitespace); any other character added, removed or changed is drift.

Decided by the builder on 2026-11-17, pending maintainer review: `editor-hook` with `on_unjudged: deny` also
closes an unjudged edit. With the binary missing, the shell fallback also reads the payload's `file_path`,
`notebook_path` and `path` strings to find their configurations. Accepted limit, pending maintainer review: a
fallback with no JSON parser cannot see a file named under any other key (as an MCP call may), so such an edit of
a file in a refusing repository is allowed from a session in an ungoverned directory or an open repository.

## Amendment (2026-11-17, fourth review): every candidate path counts, and the shell refuses what it cannot place

Decided by the builder on 2026-11-17, pending maintainer review: when the engine gives no verdict and a
configuration that governs a candidate path is not certainly open, the edit is refused whether or not the call
looked like an edit, because the engine judges every candidate path either way. The shell fallback refuses a path
with a `.` or `..` component and a path through a dangling directory link. Accepted limits, pending maintainer
review: the fallback does not see a key written with a unicode escape, or a line break between a key and its
value. Generated prose tolerates the emphasis marker only where it opens or closes emphasis, never inside a word,
path, glob or inline code; front matter is compared as the YAML value it parses to; a table's separator row
tolerates only its padding; a number starts a list item only where a list can start or continue.

The shell fallback behaviour this amendment describes was removed by the sixth-review amendment below.

## Amendment (2026-11-17, fifth review): the shell fallback places only plain paths

Decided by the builder on 2026-11-17, pending maintainer review: the shell fallback places a value under
`file_path`, `notebook_path` or `path` only when it is a plain path as written. Any other value under those keys
is refused when the session's directory has a configuration; without one, every string holding a `/` is placed
as the engine reads it (a `file:` prefix dropped, `~` and `$HOME` expanded, padding and a trailing slash
dropped) and the edit is refused when any finds a configuration. The binary refuses an edit whose payload cannot
be read, since it names no file the hook can place. Front matter is compared as YAML written back as YAML, and
a table separator cell must be one of `---`, `:---`, `---:`, `:---:`. Accepted limit, pending maintainer review:
in a repository that does not use urzua, the fallback refuses an edit whose path has a `.` or `..` component.

The shell fallback behaviour this amendment describes was removed by the sixth-review amendment below.

## Amendment (2026-11-17, sixth review): without the binary, the hook decides from the session alone

Decided by the orchestrator on 2026-11-17, pending maintainer review: when urzua cannot run, the hook command reads
no path from the payload. It finds the configuration at or above the session's directory; with none it says
nothing, with one read with certainty as open it lets the call through with a notice, and with any other it
refuses every edit and MCP call until urzua is installed or upgraded. This replaces the payload reading of the
third, fourth and fifth review amendments of this date, which a text scanner in sh and awk cannot do the way the
engine does.

The accepted limit: with urzua missing or too old, the hook decides from the session's directory only. A session
rooted in a directory with no configuration, or in a repository whose configuration is open, is not stopped from
editing a file in a different, governed repository. Install urzua to close it: with the binary present every
edited path is placed and judged. Accepted by the maintainer on 2026-11-17, for the part he accepted, in his
words: "I think acceptable limits winners was not installed. For example, file named under an unusual key is not
checked. Fair enough yet?" The orchestrator reads this as accepting that a file the fallback cannot see is not
checked; that reading, and the simplification itself, are the orchestrator's decision, pending maintainer review.

Decided by the builder on 2026-11-17, pending maintainer review: an edit whose payload the binary cannot read is
decided from the session (silent where nothing governs, refused where the configuration is not certainly open).

## Amendment (2026-11-17): an approval given at the agent host's prompt is a person's act, and what it proves

`ADR-102`, amended on 2026-11-17 with the maintainer's acceptance, lets the `acceptance` guardrail put an agent's gated
move to the person through the agent host's permission prompt instead of refusing it, when the configuration sets
`in_session: ask`. Approving the prompt writes the edit, with a receipt row in the record's revision log; declining
writes nothing. Nothing is stored and no hook is added. Approving writes the file with a revision-log row worded as recorded and not verified; declining writes nothing; the person's own edits and the commit check behave as without the mode, except that under a local `require_evidence` the row is honoured at commit as unverified. That shape was accepted by the maintainer on 2026-11-17: "I accept."

1. **A person's act, recorded as unverified.** Approving the prompt is the person's decision to make that move. The
   receipt row begins "Recorded as approved in an agent session", names the person as the host session reported them
   and where the name was read (`gh` or `git config`), and ends "not verified; the pull request check does not rely on
   it". It never says the person edited the file.
2. **What it does not prove.** Which person answered, or that a person did: a headless permission-prompt tool, a
   `PermissionRequest` hook, an SDK permission callback or a `permissions.allow` rule can answer instead, and the name is
   whatever `gh` or `git config` reports. The row is text in the record, which anything able to edit the record can
   write.
3. **The local check.** Unchanged, except that under a local `require_evidence`, with no actors file, a gated move whose
   record carries the row for that move is reported at `info` as unverified instead of as an error. A repository that
   relies on local `require_evidence` should not turn the mode on.
4. **The control is unchanged.** `diff.decider-required` on the pull request, with the gate action's actors file naming a
   login in the decider group, is the control; CI never reads the row.

The reason's wording and its 80-character title cap, the receipt row's exact text, the sanitising list and refusing the git directory to edit tools were decided by the builder and the orchestrator on 2026-11-17, pending maintainer review.

## Amendment (2026-12-09): an agent acting as the maintainer, the two exposures it leaves

Item 4 of the accepted risks, "an agent acting as the maintainer", is the one entry for both exposures below; a
mitigation for either is recorded here. The Decision is unchanged.

Agents in this repository no longer author as the maintainer: they author as the `urzuahq-agents` App, so a gated change
they open fails `diff.decider-required` until a login in the decider group approves at the head (decision 1244,
2026-12-07, recorded at `diff.decider-required` in `.urzua/config.yaml`; pull requests 751 and 754 fail it on
2026-12-09 with "the pull request author is 'urzuahq-agents[bot]'"). What remains is an agent that holds the
maintainer's own credentials, not one that merely runs beside them:

1. **A merge past the gate.** `diff.decider-required` runs in the `ci` check, and `SPEC-20` records that no ruleset
   yet makes `ci` required on `main`; once one does, a host admin can still merge a pull request whose checks fail.
   An agent holding the maintainer's admin credentials can merge a pull request in the guarded or protected class
   with no approval at its head. urzua reads the diff and cannot see how a pull request was merged, so nothing in this
   repository reports it.
2. **Accept and Apply commits under the maintainer's git identity.** A record is accepted, and a change to a protected
   path is applied, by a commit made under the maintainer's name and email: `a0d3d1d` ("Accept ADR-111", 2026-12-08) is
   authored and committed as the maintainer and unsigned. Any agent with the same credentials can write the same commit,
   and neither `diff.decider-required` nor the commit hook can tell it from the maintainer's. A pull request approval
   given with those credentials is likewise indistinguishable from the maintainer's.

Neither is closed by urzua. The mitigations are outside this repository's engine: the tool that writes an Accept or
Apply commit, or approves for the maintainer, is to show a person was present, and `garita` is to report a merge that bypassed a
failing check. Until both exist, this entry stays an accepted risk.

## Amendment (2026-12-09): `on_unjudged` and the edit-time refusal are sized by risk (`ADR-114`)

Status of this amendment: accepted by the maintainer on 2026-12-09, through `ADR-114` (status page task
2348). `ADR-114` decides accepted `RFC-56` and changes two things here:

- **`on_unjudged`.** `protected-paths` changes to `on_unjudged: allow`, with a report of the unjudged
  edit. `acceptance` stays `on_unjudged: deny`, because a gated status move decides something on a
  person's behalf.
- **Section 4's edit-time refusal narrows** to the paths that disable the means of noticing: the gate's
  own workflows and configuration (`.github`, `.urzua/config.yaml`), the override log, and the harness
  lock and cache. The post-command check and `check` report an edit to any other protected path after
  it happens, and `diff.decider-required` still requires the maintainer before it merges.

The protected-path list itself, `authority`, and the accepted-risk list are otherwise unchanged until
the configuration and documentation changes `ADR-114` names are made.

## Amendment (2026-12-10): the symlink refusal is only as strong as the gate on the configuration file

Status of this amendment: decided by the builder on 2026-12-10, pending maintainer review. It states a limit of
the amendment of 2026-11-14 (symlinked records) and what reports it; the Decision is unchanged.

- **The limit.** `identity.record-symlink-escapes` is on by default, and a configuration sets its level or `off`
  under `rules:`. Whoever can change the configuration file can therefore lower the refusal in the same pull request
  that moves a record behind a link, and the run of that pull request reads the head's configuration. The default-on
  refusal is only as strong as the gate on the configuration file: where a path gate under `authority.gates` covers
  it, lowering the rule needs a decider; where none does, the refusal holds back only an author who leaves the
  configuration alone.
- **What reports it.** `urzua doctor` warns (`symlink-refusal-gate`, `SPEC-15`) when the rule is set below `error`
  and no path gate covers the configuration file, and says it cannot see a host-side owner of the file (a code-owners
  entry). Every `check` already carries a warning notice when the rule is `off`.
- **This repository.** The rule is at its default here, so `doctor` reports nothing; `.urzua/config.yaml` is not
  among the paths `authority.gates` lists, so the limit above applies to it as written.
- **Coverage made exact** (`MILE-236`, from the review of 2026-11-15): the refusal also names a declared record
  directory, or a directory above one, that is a symlink, and a tracked entry git records as a symlink (mode 120000)
  that a checkout with `core.symlinks` false holds as a plain file; it runs on `check --stdin-path`, so the editor
  hook judges an edit at a governed path that is a link at that path, where the finding is reported.

## Amendment (2026-12-11): the maintainer's decisions on the symlink refusal, and coverage of linked record folders

Status of this amendment: the hook policy and the gate on this repository's configuration file are the maintainer's
decisions of 2026-12-10 ("Yes to both."), relayed by the central session; the rest states what the code does after the
review of pull request 836 and is reviewed in that pull request. It settles the two points the amendment of
2026-12-10 left pending, and narrows the amendment of 2026-11-07 for governed paths; the Decision is unchanged.

- **The editor hook reports; CI refuses.** Maintainer decision, 2026-12-10: a record that is a link, already tracked
  or not yet tracked, is reported by the editor hook as a warning and the edit is not refused for it; CI's `check`
  blocks it, and no waiver excuses it.
- **This repository's configuration file is gated.** Maintainer decision, 2026-12-10: `.urzua/config.yaml` is gated
  for the decider under `authority.gates`, so lowering `identity.record-symlink-escapes` here needs a decider. It is
  its own path-gate entry (`by: maintainers`), not added to the shared entry that matches the always-them list of
  decision 2607, which the protected paths in `.garita/config.yaml`, `.github/CODEOWNERS` and `AGENTS.md` repeat and
  which stays unchanged. The file is protected, so the maintainer applies that change in the same pull request; the
  "This repository" item of the amendment of 2026-12-10 is superseded by this one.
- **It narrows the amendment of 2026-11-07 for governed paths.** That amendment judges an edit "with symlinks followed
  to the end". Where `identity.record-symlink-escapes` is not `off`, an edit at a path a record type governs is judged
  for the record gates at the path it is written at, not at the link's target, so the symlink finding is reported
  there. The protected-path gates still judge the target, as that amendment says, and with the rule `off` an edit is
  judged at the end of its links as before.
- **Coverage of linked record folders.** The refusal also names a tracked link beneath a directory of a type declared
  `recursive` or `layout: folder`, where a folder of records could sit (git tracks the link and none of the records
  behind it, and the link's own path is no record's path), and a mode-120000 entry this checkout holds as a plain file
  whether `core.symlinks` is false or a file replaced the link and is not yet staged.
- **`doctor` reads the gate as CI does.** `symlink-refusal-gate` matches the configuration file against a path gate
  case-sensitively, as `diff.decider-required` does, so a gate CI does not enforce does not count.

## Amendment (2026-12-11): agents may move an ADR or RFC to a decided status

The maintainer decided on 2026-12-11, in their chat with the orchestrator: "Yeah can we just remove the
agents can't move an ADR or RFC". The Decision text above is unchanged; this repository's use of section 4
narrows to the protected paths:

1. **The type gates are removed.** This repository's `authority.gates` no longer names `adr` or `rfc`. An
   agent may move an ADR to `Accepted`, `Rejected`, `Superseded` or `Retired`, or an RFC to `Accepted`,
   `Rejected` or `Superseded`, when the maintainer has asked for that move; neither the editor hook nor
   `diff.decider-required` treats a status move as gated.
2. **The paths gate stays.** The protected paths of decision 2607 are still the maintainer's: an edit to
   them is refused or reported as the amendment of 2026-12-09 (`ADR-114`) sets, and `diff.decider-required`
   still requires a decider for a change to one. `decider_table`, `waivable` and `evidence` are unchanged.
3. **The acceptance guardrail is off.** With no type gate it has nothing to gate, and an enabled
   `acceptance` with no type gate is a load error (`SPEC-3`); `ADR-102`'s amendment of the same date records
   it.
4. **The engine is unchanged.** Type gates in `authority`, the `acceptance` guardrail and
   `diff.decider-required` remain what any repository may configure (`SPEC-3`); only this repository stops
   gating status moves.
5. **The accepted risk.** The routes past the guardrail that concern a status (a Bash command that writes
   one, a waiver that silences a gated move) no longer apply here, since no status move is gated; for the
   protected paths the list stands.

`.urzua/config.yaml` is a protected path, so the maintainer applies the configuration change; until it is
applied, the type gates and the guardrail stay in force.

## Amendment (2026-12-15): `protected-paths` keeps `on_unjudged: deny` by default (`ADR-114`)

The amendment of 2026-12-09 says `protected-paths` changes to `on_unjudged: allow`. Its default stays
`on_unjudged: deny`, and a repository may set `on_unjudged: allow` in its configuration, as this
repository does. `ADR-114`'s amendment of 2026-12-15 records why: decision 3778, answer a; the user in chat, 2026-12-15: "Fine, let's default a deny, and then you can override that in the config."

## Amendment (2026-12-15, superseding the one above): `protected-paths` defaults to `on_unjudged: allow` (`ADR-114`)

The amendment of 2026-12-09 says `protected-paths` changes to `on_unjudged: allow`; the engine follows it, and a
repository opts in to refusal with `on_unjudged: deny`. `ADR-114`'s second amendment of 2026-12-15 records why:
decision 3813, superseding decision 3778 and the amendment above (the maintainer in chat, 2026-12-15: "Yeah, I think we should have permissive by default, and they can opt in for more strictness.").

## Amendment (2026-12-24): when the base's table cannot be read, the run refuses

Status of this amendment: written by the agent that owns the engine. The maintainer accepted
the change on 2026-12-24, answering yes to "If urzua can't read the real approver list, stop the check? (changes
ADR-89)" (decision 5232), in chat: "I agree with, uh, the two questions I say yes to both of those." It
changes one sentence of the amendment of 2026-11-09 (decider table); the rest
of that amendment is unchanged.

**What it changes.** That amendment says: "A base whose config cannot be read, or whose `authority` section
does not load, is said in a warning notice and the head table is used for that run." Under `base` and `both`
the head table is the one the pull request wrote, so the fallback let a change be judged by its own table with
only a notice (`BUG-312`).

**The decision.** Under `base` and `both`, a base table that urzua cannot read is not replaced by the head's.
Where the base revision has a configuration and urzua cannot read or load what it needs from it, or where what the
change contains decides which file that is, a `--base` run whose rules include one that reads the decider table
refuses, with a `not-run` report and exit 2 that names the cause and what to do. `SPEC-3` lists the cases where
the run is judged instead of refused: by the base's file, by another file the change cannot have written, or by the
head's table when the head declares no gate and asks for neither `base` nor `both`, and the base's text names no
`authority`, so that a repository that gates nothing can repair its own broken file.

**What it does not change.** A base revision that has no configuration, or whose configuration has no `authority`
section, is still judged as the amendment of 2026-11-09 says. A configuration the caller passes from outside the
repository is the caller's own and is judged as given; the caller answers for where it comes from.

`SPEC-3` lists which cases refuse and which are judged, how the base's file is found, and what the caller must
guarantee. It is corrected there as cases are found; a correction that let the change choose its own table again
would need another amendment.

## References

- `ADR-69`, `ADR-70`, `ADR-71`: the hook, drafting commands and layered gate this extends; `ADR-70` gains an
  amendment for lifecycle commands (`/done`); `ADR-78`: the override log and `block_on`, which gains an
  amendment for the post-command check.
- `RFC-2`, `BUG-16`, `MILE-18`, `MILE-66`: identity resolution, why a verified login is not an attestation of
  who acted, and the longer-term identity binding.
- `ADR-64`: structured in, structured out. `ADR-80`: declared boundaries. `ADR-84`: status follows evidence.
- `ADR-87`: the `info` level used for an unverified local run.
- `SPEC-2`, `SPEC-3`, `SPEC-8`, `SPEC-19`: the specs this revises.
- `MILE-19` (human attestation with expiry) and `MILE-79` (a guarded edit command) are related and not
  replaced; `MILE-179` (git hooks and `doctor`) is the readiness check this extends.
- `MILE-198`, `MILE-199`, `MILE-200`, `MILE-201`, `MILE-202`, `MILE-204`: the build.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-05 | Drafted as Proposed. **Why:** Maintainer decisions, 2026-11-05 (ship an installable harness bundle in Phase 0; acceptance enforced by the harness and CI; attestation identity source a configuration option); the maintainer accepts it in a later change. | **substantive** |
> | 2026-11-05 | Amended after independent review of the Proposed text. The acceptance guardrail now claims only what holds (edit tools refused locally, Bash reported, CI evidence is authorship) and gains an "Accepted risk" section (bypasses accepted by the maintainer); the default `evidence` is `pr-author`; the `ADR-70` question is resolved by an amendment there; actor kind joins the attestation row and `RFC-2`, `BUG-16`, `MILE-18` and `MILE-66` are cited; `harness uninstall`, settings-merge rules, the `on_unjudged: deny` escape hatch and an Open questions section are added; citation and vendor-neutrality corrections. **Why:** Maintainer decisions of 2026-11-05 on the review at pull request 355; `Status` stays Proposed. | **substantive** |
> | 2026-11-05 | Status changed from Proposed to Accepted. **Why:** Maintainer decision, 2026-11-05. | **substantive** |
> | 2026-11-06 | Added an `## Amendment (2026-11-06)`, accepted by the maintainer on 2026-11-06: `require_evidence` is a config option the repository sets, the gate action always passes `--actors`, and this repository leaves it off (an action cannot set a rule option); open question 1 answered (this repository gates `Accepted`, `Rejected`, `Superseded` and `Retired` for ADRs and `Accepted`, `Rejected` and `Superseded` for RFCs). `Status` stays Accepted. **Why:** Maintainer decisions, 2026-11-06, on the review of pull request 374. | **substantive** |
> | 2026-11-06 | Accepted-risk list brought in line with the harness after a second-pass review; the decision is unchanged. A Bash write to a protected path, and any change the same command commits, is now reported by the post-command check (route 2 shrinks from silent to reported; routes 1 and 2 are still not prevented); the settings file outside the install stays unreported. An adapter failure no longer defeats `on_unjudged: deny` for `acceptance` and `protected-paths`. **Why:** the review found the report claimed more than the check did, and the adapter failing open where the configuration said deny. | **structural** |
> | 2026-11-06 | Accepted-risk list revised after the maintainer decided on 2026-11-06 to close the remaining guardrail gaps in Phase 0; the decision is unchanged. NotebookEdit and file-writing MCP tools now reach the editor hook, a Bash write to a gitignored protected file is reported by content hash, gate matching uses Unicode case folding, and a hard link is judged as the file it shares an inode with (Unix). Route 2 (the shell edit of a guardrail) joins route 1 and now includes the agent's local settings file under `.claude`; `--no-verify`, a pull request that changes its own workflow and an agent acting under the maintainer's token stay; a fifth item states what remains of the hook's reading (hard links off Unix, no Unicode normalisation, an MCP call with no path, no baseline before session start, user-level settings). A repeat of an already-reported change is silent and is documented, not changed. **Why:** the second-pass review left these gaps; the list now says exactly what remains. | **structural** |
> | 2026-11-07 | Added an `## Amendment (2026-11-07)`, accepted by the maintainer on 2026-11-07: a `harness.guardrails` name the build does not ship is a config load error for every command (`check` exits 2) with the nearest valid name suggested, and `doctor`'s `config-parses` line no longer says "no unrecognized keys" beside unrecognized harness entries. `Status` stays Accepted. **Why:** Maintainer decision, 2026-11-07, on the core-model review. | **substantive** |
> | 2026-11-07 | Added a proposed `## Amendment (2026-11-07)`, pending maintainer acceptance, after the third review of the harness: the settings command resolves the project root from `CLAUDE_PROJECT_DIR` or the outermost configuration above the current directory and refuses an edit under `on_unjudged: deny` when it cannot run the translator; an edit is judged by the outermost governed repository with symlinks followed, a dangling link included; the harness protects its own cache, lock, override log and git hooks from the edit tools; session-start compares the installed files, hook entries and `disableAllHooks` with the lock; MCP calls are read for every path-like string. The Accepted-risk list gains items 6 to 8 (a Bash write to the harness's own files, an unreadable configuration in the shell fallback, a nested repository with its own configuration), and items 1 and 5 are widened (`--assume-unchanged` is now reported; local settings and a swap between check and write are named). `Status` stays Accepted. **Why:** the third review found the wrapper failing open outside the project root, a dangling link and a nested repository escaping the gates, and several silent routes. | **substantive** |
> | 2026-11-07 | Amendment (settings command, judged repository, harness-owned paths, override-log approval by PR review) accepted. **Why:** Maintainer decision, 2026-11-07. | **substantive** |
> | 2026-11-08 | Added an `## Amendment (2026-11-08)`, accepted by the maintainer on 2026-11-08, after the fourth review of the harness: an edit is judged against the session's own repository and every governed repository that holds the file, and a deny from any wins (the "outermost" rule of the 2026-11-07 amendment is withdrawn, because two unjudged writes above the project minted a governing repository with no gates); a `.git` counts only when git accepts it; every hook command embeds the translator's sha256 and refuses to run a translator that differs; a read-named MCP tool is judged when the call names an output or carries content; MCP path strings are trimmed, NUL-cut and normalised before the length test. The Accepted-risk list is made exact (items 1, 5, 7 and 8 revised, items 9 and 10 added). `Status` stays Accepted. **Why:** Maintainer decisions, 2026-11-08, on the fourth review of the harness. | **substantive** |
> | 2026-11-08 | Corrected the `## Amendment (2026-11-08)` after review of pull request 438: with `CLAUDE_PROJECT_DIR` unset, the settings command resolves the nearest real git working tree that holds the configuration and the translator, not the outermost configuration (which let a configuration written above the project take the wrapper); `body`, `data`, `payload` and `value` join the content keys. `Status` stays Accepted. **Why:** the independent review found the wrapper still taking an outer configuration. | **substantive** |
> | 2026-11-09 | Added an `## Amendment (2026-11-09)`, documentation of existing behaviour decided by the orchestrator under the maintainer's 2026-11-07 decision that the accepted-risk list be exact, pending maintainer review: a weakening is reported once and a later edit to a formerly protected path is not (route 1); deleting or forging the harness baseline in the same command as a gate removal hides the removal (route 6); deleting the whole `harness:` section turns the guardrails off, visible to the CI diff gate (new route 11). `Status` stays Accepted. **Why:** the review of pull request 459 found these three routes behaving as described and the list naming none of them. | **substantive** |
> | 2026-11-09 | Amendment of 2026-11-09 (the accepted-risk list made exact: routes 1, 6 and 11) accepted. **Why:** Maintainer decision, 2026-11-09. | **substantive** |
> | 2026-11-09 | Added an `## Amendment (2026-11-09, outside writes)`, accepted by the maintainer on 2026-11-09: `harness.outside_writes` (`allow`, `shared` or `deny`) (with `allow_paths` for `deny`) decides how an edit-tool write outside the session's repository is judged; under `shared` a file of a linked worktree of the same repository is also judged against the session's acceptance and protected-path gates, under `deny` any such write is refused except under `allow_paths`, undeclared acts as `allow`; `init` proposes `shared`, `doctor` warns when it is undeclared with a guardrail enabled; a separate clone joins the accepted-risk list as route 12 and routes 1 and 8 name the worktree commit and the side-branch push. `Status` stays Accepted. **Why:** Maintainer decision, 2026-11-09, on the review that found a linked worktree at a commit without gates an unjudged place to write. | **substantive** |
> | 2026-11-09 | Added an `## Amendment (2026-11-09, fifth review)`, pending maintainer review: a removed or narrowed status gate, or `acceptance` switched off, is judged against the baseline in the post-command check (route 1); a change of a gate's `by` is not shrinkage (the move and the configuration are reported); the `edit` hook sets a 120 second `timeout` and the translator bounds an MCP call (all gates in one engine process for at most 512 files, then at most 8 record files). `Status` stays Accepted. **Why:** the fifth review of the harness found these behaving otherwise than the ADR promises. | **substantive** |
> | 2026-11-09 | Amendment of 2026-11-09 (fifth review: the status gates and the MCP call bound) accepted. **Why:** Maintainer decision, 2026-11-09. | **substantive** |
> | 2026-11-09 | Added an `## Amendment (2026-11-09, decider table)`, accepted by the maintainer on 2026-11-09: `authority.decider_table` (`base`, `head`, `both`; undeclared is `head`) says which revision's table `diff.decider-required` reads, closing the route where a pull request adds its author to a decider group, or deletes a gate, in the change it asks to have approved; `urzua init` writes `base`, `urzua doctor` warns when gates are declared and the key is not, and this repository declares `base`. `Status` stays Accepted. **Why:** Maintainer decision, 2026-11-09, on the review that found the rule judging a pull request against its own table. | **substantive** |
> | 2026-11-09 | Corrected the decider-table amendment after review: a base with no config or no `authority` is judged against the head table with an `info` notice (not read as no gates), and under `base` and `both` the rule's level and `fail_on` are the stricter of the base's and the head's; the problem statement no longer names an `enabled` key, and the remaining known limit is dropping `--actors` or editing the workflow (accepted risk 3). **Why:** review found a stale merge base and a rule switched off in the pull request each gave no finding. | **substantive** |
> | 2026-11-09 | Added accepted risk 13 and a sentence to the decider-table amendment, documented by the orchestrator, pending maintainer review: with a stale base that has no `authority`, the head table is judged and a pull request naming its own author as a decider passes, indistinguishable from the first introduction of `authority`; an up-to-date branch requirement or a merge queue removes the route. The amendment no longer calls the configuration a protected path in that case. `Status` stays Accepted. **Why:** the review of pull request 469 found the route undocumented. | **substantive** |
> | 2026-11-09 | Marked accepted risk 13 (a stale base) and the matching sentence of the decider-table amendment as accepted by the maintainer on 2026-11-09, replacing "documented by the orchestrator, pending maintainer review". `Status` stays Accepted. **Why:** maintainer decision of 2026-11-09: the stale-base route is an accepted risk, mitigated by requiring branches to be up to date before merging or a merge queue (`COND-0006`). | **substantive** |
> | 2026-11-09 | Stated in the outside-writes amendment that under `deny` a plain git repository or a submodule nested inside the session repository counts as outside (refused unless under `allow_paths`), and that under `shared` it stays unjudged like a separate clone (route 12). Documents existing behaviour; no decision changes. **Why:** the review of the outside-writes amendment found the nested case unstated. | **substantive** |
> | 2026-11-09 | Added an `## Amendment (2026-11-09, gate waivers)`, accepted by the maintainer on 2026-11-09: `authority.waivable` (`never`, `base`, `any`; undeclared is `any`) decides whether a waiver can silence `diff.decider-required`; under `base` only a waiver the base revision holds unchanged counts, under `never` none does, and the stricter of the base's and the head's applies; `init` proposes `never`, `doctor` warns when gates are declared and the key is not, and this repository declares `never`. Also under `base` and `both` the rule's `require_evidence` option is the stricter of the two. Risk 10 is reworded. `Status` stays Accepted. **Why:** Maintainer decision, 2026-11-09, on the review that found a non-decider accepting a record by adding a waiver record in the same pull request. | **substantive** |
> | 2026-11-09 | Corrected the decider-table amendment: the configuration is a protected path only when a gate lists `.urzua/config.yaml`, not because the base declares `authority`; `doctor` warns (`authority-config-gated`) when no gate lists it. Risk 3 now names a self-hosted gate whose binary is built from the pull request. `Status` stays Accepted. **Why:** the sixth review found the amendment claiming a protection the engine does not give, and risk 3 not naming the PR-built binary. | **substantive** |
> | 2026-11-09 | Added an `## Amendment (2026-11-09, rename pairing)`, first decided by the orchestrator, accepted by the maintainer on 2026-11-10: a record the base lacks is paired with a deleted record of the same `Stable-Id` only when the record id (type and number) is also the same, so a new Accepted record copying a deleted record's `Stable-Id` is a gated move; a slug rename still pairs, a renumber is new; the deleted copy is parsed with the type's declared document model; `status.transition-allowed` uses the same pairing. A slug rename that keeps the record id pairs even when its body changes, like an in-place edit; a case-only file rename reads as new and is gated. States that the merge-queue run passes no pull request number (the pull request run judged the change) and that an actors API outage passes the gate unless `require_evidence` is on. `Status` stays Accepted. **Why:** the seventh review reproduced a non-decider accepting a brand-new ADR with no finding. | **substantive** |
> | 2026-11-10 | Rename-pairing amendment accepted. **Why:** Maintainer decision, 2026-11-10. | **substantive** |
> | 2026-11-10 | Added an `## Amendment (2026-11-10, deletions)`, accepted by the maintainer on 2026-11-10: a record the diff deletes while its base `Status` is one a gate names is a gated move (`gated-deletion-without-decider`), judged like any other and reported by the post-command check; a rename pair is exempt; under `base`/`both` the base revision's type declaration also decides which deleted files are records of a gated type; gate statuses compare case-insensitively after trim and the status field is read case-insensitively for the gate. `Status` stays Accepted. **Why:** Maintainer decision, 2026-11-10, on the review that found a non-decider deleting an Accepted ADR with an ok check, and a lower-case `accepted` passing the gate. | **substantive** |
> | 2026-11-14 | Added an `## Amendment (2026-11-14, leaving a gate)`, decided by the orchestrator on 2026-11-14, pending maintainer review: blanking an Accepted (gated) record, stripping its header, or moving it from a gate status to a status that gate does not name (an un-accept) is a gated move like deletion (`gated-departure-without-decider`), in `diff.decider-required` and in the editor hook; and, under a `gh-verified` identity, `fix --apply`, `fix --rebaseline --apply` and `reverify --apply` require `--actor`. The Decision is unchanged. `Status` stays Accepted. **Why:** the external review found blanking or un-accepting an Accepted ADR passing both gates while deletion is gated, and 208 re-pin rows attributing an agent's re-verification to the maintainer. | **substantive** |
> | 2026-11-14 | Added an `## Amendment (2026-11-14, symlinked records)`, decided by the orchestrator on 2026-11-14, pending maintainer review: a tracked record file that is a symlink, or sits behind a symlinked directory, is refused by every command and reported by `check` as the unwaivable finding `identity.record-symlink-escapes`; no link is allowed, a same-directory alias included (`ADR-12.md` linked to `draft.txt`). The rule is on at `error` for every configuration; a configuration may set its level or `off`, and `off` raises a warning notice on every `check`. This closes the two-pull-request route (move a record out of the governed tree leaving a symlink, then accept the moved copy). The Decision is unchanged. `Status` stays Accepted. **Why:** an external review reproduced a non-decider landing an Accepted record through a symlink, and a follow-up review found the same-directory alias. | **substantive** |
> | 2026-11-16 | Added an `## Amendment (2026-11-16): what the hooks say, and to whom`: an allowed write outside the repository is silent by default (`harness.report_outside_writes`), decided by the maintainer on 2026-11-16 ("yes hook should be silent by default and n config"); the post-command check reports gate events once however they arrived, absorbs only ordinary findings brought in by git, and splits agent and person messages, decided by the orchestrator on 2026-11-16 after an independent review reproduced seven ways to launder a gated move through git, pending maintainer review (`MILE-278`). | **substantive** |
> | 2026-11-16 | Amendment of 2026-11-14 (symlinked records: a tracked record that is a symlink is refused; on by default; configurable; `off` raises a notice) accepted by the maintainer. `Status` stays Accepted. **Why:** Asked on 2026-11-16 whether to accept it as decided, the maintainer answered "Accept"; it had been decided by the orchestrator pending their review. | **substantive** |
> | 2026-11-16 | Amendment of 2026-11-14 (leaving a gate: a move out of a gated status, or deleting such a record, is a gated move; `--actor` is required with `--apply` under a verified identity) accepted by the maintainer. `Status` stays Accepted. **Why:** Asked on 2026-11-16 whether to accept it as decided, the maintainer answered "Accept"; it had been decided by the orchestrator pending their review. | **substantive** |
> | 2026-11-16 | Added an `## Amendment (2026-11-16): path gates bind the commands that write for someone`, decided by the builder on 2026-11-16, pending maintainer review: `fix --apply`, `fix --rebaseline --apply`, `fix --conflicts --apply` and `reverify --apply` write a path-gated record only for `--actor human` under a `gh`-verified login in the gate's group; `waive`, `index`, `migrate ids`, `migrate filenames` and `new` refuse under a path gate; the refusal says who can make the change; the gate rests on the verified login, since `--actor human` is a claim, and is weaker than the edit hook. `Status` stays Accepted. **Why:** `MILE-289` -- an agent's `fix --apply` wrote a record the edit hook would have refused. | **substantive** |
> | 2026-11-16 | Added an `## Amendment (2026-11-16): the post-command report weighs a gate event by the base branch`: the "arrived by a git move" wording and the stash tracking are removed, and a gate event matching the configured base ref is reported in one sentence at a lower level, still printed. **Why:** `MILE-311`, decided by the orchestrator on 2026-11-16, pending maintainer review, after the maintainer reported on 2026-11-16 that the report after a pull could not be understood. | **substantive** |
> | 2026-11-16 | Added an `## Amendment (2026-11-16): a match lowers the report only against a remote-tracking ref`, correcting the earlier amendment of that day: raw-byte and mode matching, deletion-only absent-from-both, non-UTF-8 names never match, the remote-tracking-only downgrade, the rule-change event, and the agent's own line. **Why:** `MILE-311`, decided by the orchestrator on 2026-11-16, pending maintainer review, after the third review of its pull request. | **substantive** |
> | 2026-11-17 | Added an `## Amendment (2026-11-17): the enforcer lives in the binary, and the script and its pin are removed`: the translation is `urzua harness hook`, the drafting helper `urzua harness record`, nothing executable is installed and no entry carries a hash, the binary is verified at install, the settings file and the configuration stay protected, and leftovers are removed by hand with no migration command. **Why:** `MILE-339` and `MILE-280`; accepted by the maintainer on 2026-11-17 for the points quoted in the amendment, the rest decided by the builder on 2026-11-17, pending maintainer review. | **substantive** |
> | 2026-11-17 | Added an `## Amendment (2026-11-17, review): the hook fails closed`: the text fallback refuses whatever it cannot read with certainty, stdout is printed only on success, a panic or the hook's deadline refuses, an unknown verdict is unjudged, generated code compares exactly, the test seams need the `test-seams` feature. **Why:** review of the pull request that moved the harness into the binary; the fallback decided by the orchestrator on 2026-11-17, the rest by the builder, both pending maintainer review. | **substantive** |
> | 2026-11-17 | Added an `## Amendment (2026-11-17, second review): one rule for an unjudged edit, and no configuration is not governed`, and marked the builder's statements in the first amendment of this date as pending maintainer review. **Why:** second review of the pull request that moved the harness into the binary; the not-governed rule decided by the orchestrator on 2026-11-17, the rest by the builder, both pending maintainer review. | **substantive** |
> | 2026-11-17 | Added an `## Amendment (2026-11-17, third review): an unjudged edit is decided from the engine's inputs`: path placement and configuration discovery as the engine does them, silence only where nothing governs any path, the closed list of formatter differences, `editor-hook` deny honoured, and the shell fallback's limit stated. **Why:** third review of the pull request that moved the harness into the binary; the placement rule and the drift list decided by the orchestrator on 2026-11-17, the rest by the builder, all pending maintainer review. | **substantive** |
> | 2026-11-17 | Added an `## Amendment (2026-11-17, fourth review): every candidate path counts, and the shell refuses what it cannot place`. **Why:** fourth review of the pull request that moved the harness into the binary; decided by the builder on 2026-11-17, pending maintainer review. | **substantive** |
> | 2026-11-17 | Added an `## Amendment (2026-11-17, fifth review): the shell fallback places only plain paths`. **Why:** fifth review of the pull request that moved the harness into the binary; decided by the builder on 2026-11-17, pending maintainer review. | **substantive** |
> | 2026-11-17 | Added an `## Amendment (2026-11-17, sixth review): without the binary, the hook decides from the session alone`, replacing the shell fallback's payload reading and stating the one accepted limit. **Why:** sixth review of the pull request that moved the harness into the binary; the simplification decided by the orchestrator on 2026-11-17, pending maintainer review; the limit's acceptance quoted from the maintainer for the part he accepted. | **substantive** |
> | 2026-11-17 | Noted in the fourth- and fifth-review amendments that the shell fallback behaviour they describe was removed by the sixth; in the sixth, the maintainer's sentence stands alone and the gloss is stated as the orchestrator's reading. **Why:** seventh review of the pull request that moved the harness into the binary. | **evidence** |
> | 2026-11-17 | Added an `## Amendment (2026-11-17): an approval given at the agent host's prompt is a person's act, and what it proves`. **Why:** `ADR-102` Consequences require it, and the maintainer accepted the amendment of `ADR-102` on 2026-11-17 ("I'm happy for you to amend ADR 102. I'll give you my acceptance.") that makes the host's prompt the first mechanism; the amendment's content was decided by the builder on 2026-11-17, pending maintainer review. | **substantive** |
> | 2026-11-17 | Rewrote the amendment of the same day on approvals given at the agent host's prompt after a security review: the receipt is a local record and names the person as the session reported them, not as verified; the limits of a forgery by shell, what reports it and the one control to rely on are stated in full. **Why:** a security review of the pull request that builds it showed a shell can forge an approval naming a decider; decided by the builder on 2026-11-17, pending maintainer review. | **substantive** |
> | 2026-11-17 | In the amendment on approvals given at the agent host's prompt: a gated move with no approval is judged as without the mode, so a person's own edit is not blocked at commit; a pending or invalid approval stays an error. **Why:** the orchestrator withdrew the instruction that made a move with no approval an error, because it blocked a maintainer committing an acceptance he made himself, the pain this work exists to remove. | **substantive** |
> | 2026-11-17 | Rewrote the amendment on approvals given at the agent host's prompt for the mode with nothing stored. **Why:** Removing the stored approval, with the shape stated here (nothing stored; no second hook, no approvals folder, no forgery report; approving writes the file with a revision-log note worded as recorded and not verified; declining writes nothing and leaves nothing behind; hand edits and the commit check as before, except that under a local `require_evidence` the note is honoured at commit as unverified), was accepted by the maintainer on 2026-11-17: "I accept." | **substantive** |
> | 2026-11-18 | Closing note on this pull request's earlier rows: the second and third rows of 2026-11-17 about the amendment on approvals given at the agent host's prompt (the rewrite after a security review, and the change for a gated move with no approval) describe intermediate states the merged change does not contain (a stored approval, its pending, confirmed and invalid states, and a report of approvals a shell command wrote); the latest rewrite describes what ships. **Why:** rows are history and stay; this says which of them never shipped. | **structural** |
> | 2026-12-09 | Amendment added: item 4, an agent acting as the maintainer, tied to two exposures (a merge past the gate; Accept and Apply commits under the maintainer's git identity). The Decision is unchanged. **Why:** a security report relayed by central on 2026-12-09 asked that the entry name both exposures so their mitigation is recorded in one place: "Tie that entry to two concrete exposures, so the mitigation lives in one place". | **substantive** |
> | 2026-12-09 | Amendment added: `on_unjudged` for `protected-paths` becomes allow and section 4's edit-time refusal narrows, per `ADR-114`. Decision text unchanged. **Why:** `ADR-114`, accepted by the maintainer on 2026-12-09 (status page task 2348, ff03e31), amends this record. | **substantive** |
> | 2026-12-11 | Amendment added: agents may move an ADR or RFC to a decided status; this repository's section 4 gates narrow to the protected paths and the acceptance guardrail is off. Decision text unchanged. **Why:** the maintainer, in their chat with the orchestrator on 2026-12-11: "Yeah can we just remove the agents can't move an ADR or RFC". | **substantive** |
> | 2026-12-11 | Note: #840 applied the amendment of 2026-12-11 to `.urzua/config.yaml` (e98903a): no `adr` or `rfc` type gate and the `acceptance` guardrail off. Amendment and Decision text unchanged. **Why:** records where the amendment's configuration change landed. | **structural** |
> | 2026-12-10 | Added an `## Amendment (2026-12-10): the symlink refusal is only as strong as the gate on the configuration file`, decided by the builder on 2026-12-10, pending maintainer review: the default-on refusal can be lowered by whoever can change the configuration file, `urzua doctor` warns when it is lowered in a file no path gate covers, this repository's configuration file is not path-gated, and the refusal's coverage (symlinked record directories, mode 120000 under `core.symlinks` false, `check --stdin-path` and the editor hook) is stated. The Decision is unchanged. `Status` stays Accepted. **Why:** `MILE-236` asks that `ADR-89` state the limit; the review of 2026-11-15 reproduced the cases the refusal missed. | **substantive** |
> | 2026-12-11 | Added an `## Amendment (2026-12-11): the maintainer's decisions on the symlink refusal, and coverage of linked record folders`: the hook policy ("the editor hook reports; CI refuses") and the gate on this repository's `.urzua/config.yaml` recorded as the maintainer's decisions of 2026-12-10 ("Yes to both."); the narrowing of the amendment of 2026-11-07 for governed paths stated; coverage of a link beneath a `recursive` or `layout: folder` type's directory, and `doctor` matching gates as CI does. The Decision is unchanged. **Why:** the review of pull request 836 found the recursive-folder gap, the case-folding mismatch and asked for the narrowing to be explicit; the maintainer decided both open points on 2026-12-10, relayed by the central session. | **substantive** |
> | 2026-12-15 | Added the amendment of 2026-12-15: `protected-paths` keeps `on_unjudged: deny` by default (`ADR-114`). Decision text and the amendment of 2026-12-09 unchanged. **Why:** decision 3778, answer a ("Fine, let's default a deny, and then you can override that in the config."); `BUG-289`. | **substantive** |
> | 2026-12-15 | Added a second amendment of 2026-12-15, superseding the first: `protected-paths` defaults to `on_unjudged: allow` (`ADR-114`). Decision text and the amendment of 2026-12-09 unchanged. **Why:** decision 3813 ("Yeah, I think we should have permissive by default, and they can opt in for more strictness."), superseding decision 3778; `BUG-289`. | **substantive** |
> | 2026-12-24 | Added an `## Amendment (2026-12-24): when the base's table cannot be read, the run refuses`. It changes the sentence of the amendment of 2026-11-09 (decider table) that fell back to the head table with a warning; the Decision text is unchanged. **Why:** `BUG-312`; the maintainer's yes to decision 5232 (2026-12-24), in chat: "I agree with, uh, the two questions I say yes to both of those." | **substantive** |
