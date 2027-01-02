# The agent harness

If an AI agent writes records in your repository, urzua can judge its edits before they land. The
harness is a bundle, embedded in the binary and versioned with it, that you install into the
agent's project settings. It does three jobs:

- **Judge an edit** to a record before it is written, and say what is wrong with it.
- **Report after a shell command** which records the command changed, and run `check` on them.
- **Refuse an agent's move** of a record to a status a person must set (accepting a decision), and
  an agent's write to a protected path, where you have declared who may do those things.

Nothing is enabled unless the config names it.

## Install

Declare what you want in `.urzua/config.yaml`:

```yaml
harness:
  adapters: [claude-code]
  instructions_file: AGENTS.md
  outside_writes: shared
  guardrails:
    editor-hook:   {enabled: true, on_unjudged: allow, pending_pair: allow}
    session-start: {enabled: true}
    post-command:  {enabled: true}
```

Then:

```sh
urzua harness adapters          # the adapters this binary embeds
urzua harness install --dry-run # what would change
urzua harness install
```

`install` writes, for each adapter:

- drafting commands for the agent, one per record type plus `amend`, `done`, `repin` and `reverify`
  (for `claude-code`: `.claude/commands/*.md`);
- hook entries merged into the agent's project settings (`.claude/settings.json`), each calling
  `urzua harness hook claude-code <event>`;
- one block in the instructions file, between `<!-- urzua-harness:begin -->` and
  `<!-- urzua-harness:end -->`, telling the agent what it must not do;
- `.urzua/harness.lock`, recording a hash of everything written.

It writes no executable file and no hash into a hook entry: the binary does the work, and it was verified
when you installed it. A generated command or instructions block tolerates only what a formatter changes
(whitespace and wrapping, blank lines, indentation, list markers and numbering, the emphasis marker, table
padding); any other character added or changed is drift. Indentation alone never is, even where it nests a step
or turns a line into a code block, because the text stays visible to the agent reading it. Running a formatter
over what `install` wrote is therefore not drift; the lock and the settings file can be re-indented too.

It never overwrites a file that differs, refuses a settings file it cannot merge into (exit 2), and
run twice produces identical bytes. Commit all of it. With no `harness` key and no `--adapter`,
`install` writes nothing and says so. It names what it skipped (a guardrail the configuration leaves off, the
instructions block with no `instructions_file`) and the key that turns it on.

The hooks need `urzua` on the `PATH` the agent runs its hooks with. When it is not there, or is a release
without `urzua harness hook`, the hook command says so and names the fix. When the binary runs but its engine
gives no verdict, the binary decides from the inputs the engine reads: if no `.urzua/config.yaml` governs any
targeted path (none at or above it, links resolved) nor the session's directory, nothing is governed and the hook
says nothing; if one is found and is not read with certainty as letting an unjudged edit through, the edit is
refused. Read with certainty as open means: `acceptance` not enabled without `on_unjudged: allow`, and
neither `protected-paths` nor `editor-hook` enabled with an `on_unjudged` other than `allow`.

When the binary cannot run at all (not on `PATH`, unable to start, a release without `urzua harness hook`, or
dying without an answer), the hook command reads no path from the payload and decides from the session alone: from
`CLAUDE_PROJECT_DIR` and from the working directory, each resolved to its physical path, it looks for the nearest
`.urzua/config.yaml` at or above. With none, it says nothing, on stdout or stderr. With one, it lets the call
through and prints the agent CLI contract's `not-run` report as the host's message, saying the edit was NOT judged
and that CI will judge the change (`ADR-114` item 1). It does not read the configuration, so this holds whatever
`on_unjudged` says: without the binary nothing can tell a protected file from another, and the merge gate, which
fails closed, is where the change is judged.

A panic inside the binary, or an engine that does
not answer before the hook's own deadline (15 seconds short of `hook_timeout_seconds`), also ends in a
refusal, as one JSON document.

To install it once per machine instead, or as well, see
[install once per machine, or commit to the repository](adopt.md#10-optional-agent-hooks).

### Upgrading from 0.4.8 or earlier

Releases up to 0.4.8 installed a script and pinned its sha256 in each hook command. Nothing removes them
for you; `urzua harness status`, `urzua doctor` and the session-start check name what is left. By hand:

```sh
git rm .claude/hooks/urzua-claude-code.py .claude/hooks/urzua-record.sh
# In .claude/settings.json, delete the three hook entries whose command mentions
# .claude/hooks/urzua-claude-code.py (PreToolUse on Write|Edit|..., PostToolUse on Bash, SessionStart).
urzua harness update    # writes the entries that call the binary, the commands and the lock
urzua harness status    # "status": "ok"
```

Where the installed files and entries still match the lock, `urzua harness update` alone does all of
this: it replaces the entries it owns and deletes the files the bundle no longer ships. The steps above are
for a repository where a person changed them.

## Keep it in sync

| Command | Does |
|---|---|
| `urzua harness status` | Compares the lock with the files, the hook entries, the instructions block and the binary. Reports what is missing, modified or out of date, and a setting that switches every hook off (`disableAllHooks`). Exit 1 on any. |
| `urzua harness update [--force] [--dry-run]` | Rewrites the files whose hash still matches the lock. A file a person changed is reported and left alone unless `--force`. Run it after upgrading urzua. |
| `urzua harness uninstall [--dry-run]` | Removes the files whose hash matches the lock, takes the hook entries and the block out of the shared files, reports what a person changed and leaves it, and deletes the lock last. |

`install`, `update` and `uninstall` change a file under a path gate only for a person in the gate's group, who adds
`--actor human`; otherwise they change nothing and say which gate refused ([Where a command may
write](commands.md#where-a-command-may-write)). A job that runs one of them with nobody attesting needs the files it
changes to be under no path gate.

If [agent-harness-kit](https://github.com/urzuahq/agent-harness-kit) decides on edits here, put the whole
edit entry that `agent-harness-kit settings claude-code` prints in the place of urzua's. These commands
then show it as `handed-over`, count it as in order and leave it alone. Print and place it again when
`status` says that its fallback or its timeout no longer fits. [SPEC-24](../specs/SPEC-24-the-harness-request-verdict-and-adapter-layout.md)
has the exact conditions.

## The guardrails

A guardrail is on only when named with `enabled: true`. The names are fixed; a name the build does
not know is a load error, with the nearest valid name suggested.

| Guardrail | Judges | Default on an unjudged edit |
|---|---|---|
| `editor-hook` | A write to a record, before it lands: runs the rules that can judge one record against the proposed content (`check --stdin-path`). | `allow`, with a message |
| `session-start` | At the start of a session: that the harness can do its job. | not applicable |
| `post-command` | After a shell command: runs `check` on the records git shows as changed, and reports. It never blocks. | not applicable |
| `acceptance` | An agent's move of a record to a status your `authority` table reserves for a person. | `deny` |
| `protected-paths` | An agent's write to a path your `authority` table protects (the harness's own files, CI workflows, `.urzua/config.yaml`, anything you list); with `refuse_at_edit`, only the paths it names are refused and the rest are reported after the edit. | `allow`, with a message; `deny` is opt-in |

### A change that needs two records to agree

Some rules judge two records together: under a declared relation pair (`relation.pair-reciprocity`) or the
combined supersession field (`relation.supersession-reciprocity`), if record A says it supersedes B, B must say
it is superseded by A. The editor hook judges one file at a time, so neither half matches until both exist.

`editor-hook.pending_pair` decides what happens to the first half:

- `allow` (the default): an edit whose only new errors are such findings, each satisfied by one edit of
  another record, is allowed. The message the agent reads names the other record, the field and value to add,
  and the command that writes it, `urzua fix --apply --ids <other record> --actor agent`, which
  changes only that field and adds a revision-log row. When the other record is a protected path, the edit
  is refused instead: an agent can write that record neither by an edit nor by `urzua fix`, so a decider
  makes the paired change. It never changes a `Status`: [`urzua supersede`](commands.md#supersede) moves a
  replaced record, when a person asked for it, and is held by the gate where your `authority` table names the status.
- `refuse`: the edit is refused as it was before this key existed, and the refusal names the same command.

One finding is outside this key. On a type that declares `statuses.superseded`, an edit that accepts a record is not
refused because a record it is linked to by a two-way field is accepted too, whichever value is set. The replacement
is accepted first and the old record moves after, so refusing would leave no order for the two edits. `urzua check`
reports the two until the old record moves, and the hook's message says so when the finding is on the edited record.
No other edit gets this: linking two accepted records, or taking a superseded record back to accepted, is refused.

The commands that write records on someone's behalf honour path gates as the hook does. `urzua fix --apply`,
`fix --rebaseline --apply`, `fix --conflicts --apply`, `reverify --apply` and `supersede --apply` write a path-gated record only for
`--actor human` under a `gh`-verified login in the gate's group, and refuse an agent; `waive --apply`, `index
--apply`, `migrate ids --apply`, `migrate filenames --apply` and `new` take no actor and refuse under a path gate.
Each refusal names the gate's group and its logins. A repository with no path gate is unaffected. `--actor human`
is the caller's claim, so this rests on the `gh`-verified login being in the group: an agent running under a
member's own token can pass `--actor human` and write. It stops an agent with its own identity or no verified
login, and accidental writes; the edit hook, which refuses the agent whatever it claims, is the stronger guard.

Any new error not named above still refuses, and the gates are unchanged: an edit that writes the second
half and moves the record to a gated status is still refused for the status. A pair left unmatched is still a
`urzua check` finding, so the post-command hook reports it and pre-commit and CI block it. The default `allow`
is the maintainer's decision of 2026-11-16; set `pending_pair: refuse` to refuse a missing half.

### How much the editor hook says

By default the editor hook says one line about an edit nothing blocks, to the agent alone:

```text
urzua: docs/adr/ADR-7-cache.md ok (59 rules ran; 2 info)
```

A warning adds one line of its own, also to the agent alone. A block lists each finding on one line and says
what to do. `editor-hook.output` changes this:

```yaml
harness:
  guardrails:
    editor-hook:
      enabled: true
      output: {level: short}   # silent | short | verbose
```

`silent` prints nothing for an edit nothing blocks, warnings included; `verbose` names the rules a single-record
edit cannot judge, lists info findings and the full explanation under a block, and shows the report to the
person as well. Any part can be set on its own and wins over the level: `pass_line`, `rules_ran`,
`skipped_rules`, `warnings`, `info`, `blocking_detail` and `system_message`, each `true` or `false`
(`SPEC-3` has the table). No level hides a block, an edit urzua could not judge, or the other half a relation
pair still needs, and `urzua check` always reports every rule.

`on_unjudged` (`allow` or `deny`) is what happens when the guardrail cannot run: the hook is missing,
the config does not load. `acceptance` defaults to `deny` because an unjudged status gate is not a
gate; the agent's edit is refused, and a person's is not, since a person edits outside the agent.
`protected-paths` defaults to `allow`: the edit goes through with a report, and CI's gate, which fails
closed, judges the change; set `on_unjudged: deny` on it to refuse the agent's edit instead. `acceptance` and `protected-paths` need an `authority` table in the config (a load error
otherwise), which names the decider groups and the gates:

```yaml
authority:
  decider_table: base        # read who may decide from the pull request's base revision
  deciders:
    maintainers: {logins: [alex]}
  gates:
    - {type: adr, to: [Accepted, Rejected, Superseded], by: maintainers}
    - paths: [".github/workflows", ".urzua/config.yaml"]
      by: maintainers
```

List `.urzua/config.yaml` under `paths` wherever you use `authority`, as above: it declares the gates, and
`urzua init` may make a deleted one again, which then declares none.

See `SPEC-3`, "Who may accept a record", for the full table. In CI the same table is enforced on a
pull request by the `diff.decider-required` rule, fed by the gate action's `actors` input
([CI](ci.md)).

### Refused at edit time, or reported after it

By default `protected-paths` refuses an agent's edit to every protected path. `refuse_at_edit` narrows that
refusal to the paths that disable the means of noticing a change (`ADR-114` item 3):

```yaml
harness:
  guardrails:
    protected-paths:
      enabled: true
      on_unjudged: allow
      refuse_at_edit: [".github", ".urzua/config.yaml"]
```

What is refused and what is only reported:

| Act | Refused when it is made | Reported after it is made |
|---|---|---|
| An agent's edit-tool write to a path `refuse_at_edit` names (every protected path when the key is absent) | yes | |
| An agent's edit-tool write to the files the harness keeps (`.urzua/cache`, `.urzua/harness.lock`, the override log, the git directory) | yes, always | |
| An agent's edit-tool write to any other protected path | | the post-command check, `check`, and `diff.decider-required` before merge |
| An agent's edit-tool move to a gated status (`acceptance`) | yes (or put to the person under `in_session: ask`) | |
| A shell command that writes a status or a protected path | | the post-command check, and CI |
| An edit, commit or push when urzua cannot run | | the hook's `not-run` report; CI judges the change |
| A pull request whose gated change no decider authored or approved | yes, by `diff.decider-required` in CI | |

`refuse_at_edit` takes path entries matched as `authority.gates` `paths` are (case folded); a path it names that no
gate protects is not refused by it.

### A judge for protected-path edits

`protected-paths` can put an edit it would refuse to a command you configure, which decides it (`MILE-439`):

```yaml
harness:
  guardrails:
    protected-paths:
      enabled: true
      judge:
        command: [decision-agent-kit, judge]   # argv, run with no shell, in a checkout of HEAD
        timeout_s: 10                           # default 10
        on_error: escalate                      # escalate (default) | refuse; allow is a configuration error
```

Without `judge`, nothing changes. With it, an agent's edit-tool write to a protected path that would be refused
is first written to the command's stdin as one JSON object:

```json
{
  "schema": "urzua.judge/1",
  "path": ".claude/settings.json",
  "tool": "Write",
  "actor": "agent",
  "repo": {"root": "/abs/repo", "head": "<sha>", "remote": "<origin url>"},
  "gate": {"entry": ".claude", "by": ["maintainers"]},
  "before": "<file text>",
  "after": "<file text>",
  "diff": "--- a/.claude/settings.json\n+++ b/.claude/settings.json\n@@ ...",
  "urzua_version": "0.4.30",
  "released_versions": ["0.4.30", "0.4.29"],
  "harness_update": {"version": "0.4.30", "writes_path": true, "content": "<text>", "after_matches": true}
}
```

- `tool` is `Write`, `Edit`, `MultiEdit`, `NotebookEdit`, `mcp` (a file-writing MCP tool) or `ci`; `actor` is
  `agent` or `ci`. `head` and `remote` are `null` where git has none.
- `before` is `null` for a new file and `after` `null` for a deletion. `diff` is a unified diff with `a/` and `b/`
  prefixes and three lines of context, `/dev/null` for a side that does not exist.
- `released_versions` lists this build's `CHANGELOG.md` release headings, newest first, compiled in.
- `harness_update` says what `urzua harness update` at this version would do to the path, rendered as
  `update --dry-run` renders it: whether it would write the file, the text it would leave (`null` when it writes
  nothing there or removes it), and whether `after` is exactly that text.

The command answers on stdout, exit 0: `{"verdict": "allow" | "escalate" | "refuse", "reason": "<one line>"}`.

| Verdict | The edit |
|---|---|
| `allow` | goes through, with `protected-paths: <path> allowed by the judge: <reason>` in the agent's hook context; the other gates still apply |
| `escalate` | is refused with `<reason>; a decider must approve this`, never put to the person under `in_session: ask` |
| `refuse` | is refused with the reason |
| a nonzero exit, a timeout (the command is killed), more than 64 KiB of stdout, output that is not a verdict, a file before the edit reached through a symbolic link or not valid UTF-8 | goes to `on_error`: escalated or refused, never allowed |

Never judged, and refused as before: the files the harness keeps (`.urzua/cache`, `.urzua/harness.lock`, the
override log, the git directory and any `.git` pointer file), and an edit of the configuration file that changes
its `harness` or `authority` block, compared as parsed YAML. A judge cannot be used to turn off or weaken a
guardrail or a gate, the judge itself included; an edit to another key of the configuration is judged.

The command runs in a temporary checkout of the committed revision: `HEAD` at edit time, the merge base in CI. A
script or policy file it names by a relative path is the committed one, so an edit to it in the work tree, or in
the pull request, does not change the judge until it is committed and merged.

In CI, `diff.decider-required` asks the judge the **base revision's** configuration declares about each changed
protected path (`tool` and `actor` `ci`, the merge base's copy as `before`, `harness_update` planned from the merge
base), never one the pull request adds or changes. Only `allow` drops the decider requirement for that path; every
answer is reported as an `info` note. A path that path gates of two decider groups cover, and a copy reached through
a symbolic link or not valid UTF-8, are not put to the judge and still need a decider.

### Asking the person about a gated edit

By default the `acceptance` guardrail refuses an agent's move to a status the `authority` table reserves, and a
person makes the move outside the agent. Set `in_session: ask` to have the person asked instead, through the agent
host's own permission prompt (`ADR-102`, amendments of 2026-11-17):

```yaml
harness:
  guardrails:
    acceptance: {enabled: true, in_session: ask}   # refuse (default) | ask
```

The person is asked only when all of these hold: an agent's Write, Edit or MultiEdit moves one existing record from one
status into another that exactly one gate reserves; the path as written is the record's path; the write has no other gated name (the file a link or
a hard link leads to); the Claude Code permission
mode is `default`; the call comes from the main session; no override is named for the call; and the session's name (the
`gh` login, else `git config user.name`) is a login in the gate's decider group. Anything else is answered exactly as
without the mode, or refused with what to do (a move more than one gate reserves goes through a pull request).

The prompt's reason opens with urzua's own sentence, built only from values checked against the configuration (the
record's id in its type's form, the status it leaves and enters as declared values, the gate and the group) and saying
that the whole file as shown, body included, is what is approved. A second sentence says that approving also writes a
row recording this as approved in an agent session, unverified, and names the date field it fills. The record's title,
as the title rules read it, follows, marked as the agent's text and cleaned. The edit shown is the agent's edit with the
blank date fields the entered status requires set to today and this row added to the revision log, in the file's own
line endings:

`Recorded as approved in an agent session, not verified: ADR-1 Status moved from 'Proposed' to 'Accepted' (gate: ...); by Alice, as the host session reported them (name read from gh); the pull request check does not rely on it.`

Approving writes that file; declining writes nothing. Nothing is stored and no hook is added.

**Where the host shows no prompt** (`bypassPermissions`, `acceptEdits`, `auto`, `dontAsk`, `plan`; `ADR-105`), the same
mode answers the main session's gated Write, Edit or MultiEdit with a refusal that holds the exact input of one
AskUserQuestion call. Its question begins `urzua approval <nonce>:`, names the record, the move, the gate and the
group, and ends with `Repository: <root>`, the repository whose gate asked; its choices are `Approve <nonce>` and `Decline`. urzua's hook before the call refuses it if its input already
carries `answers`, or if the wording or choices were changed; urzua's hook after the call reads the answer from the
tool's result. Choosing `Approve <nonce>` keeps a one-use approval in that repository's `<git common dir>/urzua/approvals` for five
minutes, so a session started in one repository can approve a move in another; the agent's retry of the same edit, with the same content, in the same session, is then written without a
prompt, with the receipt row above naming the question and the host (`answering urzua's question <nonce> in an agent
session under the host '<CLAUDE_CODE_ENTRYPOINT>'`). A decline, free text, an idle timeout or a question urzua's hook did
not see first approves nothing. The two hooks are added by `urzua harness install`; until it is run again the question
is asked but no answer is recorded.

This is a guard for the normal case, not a security boundary: the host and its permission layer are trusted to report
the person's answer, as for the permission prompt. Known ways past it: another hook or a host program that answers the
question in the person's place; a shell command that writes an approval file, or runs `urzua harness run answer` itself;
a person who approves without reading.

**The local commit check.** Unchanged, with one addition: where `require_evidence` requires evidence on the run (`true`, or `expected` on a run marked `--actors-expected`) and there is no actors file, a
gated move whose record carries a receipt row for that move is reported at `info`, saying it is recorded as approved in an
agent session and not verified, where it would otherwise be an error. A receipt row for a gated move is a row of the record's declared revision log, read as that log with its date and class columns, that is in the head copy and not in the base copy the check compares against (the record at the merge base), whose narrative begins "Recorded as approved in an agent session, not verified" followed by this record's id, the status the move leaves and the status it enters (`<id> <field> moved from '<from>' to '<to>'`), and whose date is the date the check reads for that row's change: the day of the commit that added it (the later of its author and committer days), or the evaluation date while it is uncommitted. The row is text and unverified: the name in it is not checked. Where it does not (`false`, or `expected` on a run with no `--actors-expected`), nothing changes.
CI, which has the actors file, never reads the row.

**The git directory.** Wherever `protected-paths` is on, with the mode on or off, the edit tools are refused any write
under a git directory: the repository's `.git`, a `.git` pointer file, and the resolved git and common directory of the
path's repository wherever they are (a separate git directory, a symlinked `.git`, a submodule's, a bare repository's).
The refusal comes before anything else, including an edit the hook cannot place. An agent can therefore no longer edit
`.git/info/exclude`.

**Limits.** The receipt row is text in the record: anything able to edit the record can write it, so a repository that
relies on local `require_evidence` should not turn the mode on. A prompt can be answered by something other than a person,
and the payload does not show it: a headless run with a permission-prompt tool, a `PermissionRequest` hook, an SDK
permission callback, or a `permissions.allow` rule; the adapter reads only `permission_mode` and `agent_id`. The name is
whatever `gh` or `git config` reports. **The pull request check, with the gate action's actors file naming a login in the
decider group, is the control.**

`outside_writes` decides how a write outside the session's repository is judged: `allow` (leave it to
that repository), `shared` (also judge a file of a linked worktree of the same repository by the
same gates; recommended) or `deny` (refuse an agent's write outside, except under `allow_paths`).
`urzua init` proposes `shared`.

An agent's write that is allowed and lands outside the repository (a note, a scratch file) prints
nothing. Set `report_outside_writes: true` under `harness` to see the old notice, "urzua did NOT judge
this edit ... is outside the repository", for each such write. A refused write, and an edit inside the
repository that urzua could not judge, are reported either way.

The post-command check prints nothing for a command that changed nothing governed. A gated move or a
protected-path change is reported once, to you, however it arrived. Ordinary findings in records a pull or
checkout brought in are not reported. The agent gets a short line; you get a message only for a gated
move, a protected-path change, or a check that could not run.

A check that could not run says so in one line, once per session for each reason:

```text
urzua harness (post-command): NOT judged (git status failed, ...); run 'urzua check' before committing.
```

The same reason on a later command says nothing; a new session says it again. The note that the protected-path
scan stopped at its file cap is said once per session the same way. A shell inside a submodule git cannot open
(common in a worktree whose submodules were never initialised) is judged through the repository around it, so
it says nothing at all. `post-command.output` changes this:

```yaml
harness:
  guardrails:
    post-command:
      enabled: true
      output: {level: short}   # silent | short | verbose
```

`silent` drops the agent's findings lines; `verbose` gives the full explanation. Any part can be set on its own:
`findings`, `detail`, and `repeat` (say an unjudged reason on every command), each `true` or `false` (`SPEC-3`
has the table). No level hides a gated move or a protected-path change, or the first report of a reason a
command could not be judged.

When the repository enables `status.children-agreement` ([config](config.md#containment-part_of)), the post-command report
also says, in one line per parent, when a record the command changed contradicts the status of the record it is part of
("PARENT is still 'Planned' while CHILD is now 'Active'"), and the editor hook's message for an allowed edit says it for a
proposed child. Neither blocks; the finding itself is on the parent's file. With the rule off, nothing is added.

Each gated change is compared with a base branch: the file as it is after the command, its mode and its
raw bytes (no filters run) against the same path in that branch's tree (a symlink or an executable bit
the branch does not have never matches). When every one matches, as after a fast-forward
`git pull` of the default branch, you get one sentence, such as "the command changed 2 gated path(s) (.github/workflows/ci.yml,
docs/adr/ADR-1-a.md), and each now holds exactly the content on origin/HEAD (origin/main), so nothing
needs doing", at level `info`. Only a remote-tracking base (`refs/remotes/...`) lowers the level: with a local ref such as
`HEAD` the matching paths are listed at `error`, since the agent can move that ref and the match proves
nothing. Changing `base` or `base_match` is itself reported at `error`, and lowers nothing for that
command, even when the configuration file is not a protected path. A command that edits the configuration is judged by the comparison rule
from before it, and is lowered only when the configuration file itself matches that base. A change
that differs is reported at level `error` under its gate, each gate named once, even when it arrived in
the same command as changes that match. Two keys of the guardrail set this:

```yaml
harness:
  guardrails:
    post-command: {enabled: true, base: origin/HEAD, base_match: info}   # base_match: info | warning | error
```

The comparison uses your local refs, and an agent can move those (`git update-ref`, a commit on the local
base branch), so it is advisory: it lowers how loudly a change is reported, never whether, and CI, which
compares with the real remote, is the guarantee. A base that does not resolve compares nothing, and every
change keeps level `error`, and the report says there is no base ref to compare with.

## The newer-bundle notice

When `.urzua/harness.lock` was written by a newer urzua than the one running, the session-start check
reports it: "the installed bundle (X) is newer than this binary (Y): update urzua". Set
`harness.update_command` (for example `make urzua-install`) and the line ends "update urzua: run
`make urzua-install`" instead. `harness.guardrails.session-start.output.version` sets how it is reported: `warning` (the default) lists it
as a problem, `info` tells the agent alone (not counted, not shown to the person), `off` drops it. `harness
status` names `update_command` too. Only a binary that includes this change reads these keys; an older one
reports them as unknown.

## Limits

`limits` sets how much of one agent call the harness reads, and how long the agent waits for the
editor hook. Every key is optional; one you leave out keeps its built-in value, so a config without
`limits` behaves exactly as before.

```yaml
harness:
  limits:
    hook_timeout_seconds: 180   # 120 to 600; default 120
    paths_per_call: 1024        # default 512, and never lower
```

Every key is a security floor: you may raise it, never lower it. That includes the hook timeout,
because Claude Code lets a call through when the hook runs past it. A lower
value, a key urzua does not know, or a value that is not a whole number stops the config from
loading, with a message naming the key and the floor. Raising a cap moves only the number. A call
beyond it is still an edit that was not judged, and `on_unjudged` decides what happens to it.

| Key | Default | Bounds |
|---|---|---|
| `hook_timeout_seconds` | 120 (at most 600) | seconds the agent waits for the editor hook |
| `paths_per_call` | 512 | files of one call judged against the gates |
| `records_per_call` | 8 | record-checking writes of one MCP call judged |
| `loose_strings_per_call` | 512 | other strings of one MCP call looked at as possible paths |
| `input_depth` | 24 (at most 256) | nesting levels of one MCP call's input read |
| `path_length` | 4096 | characters of a string read as a path |
| `string_length` | 65536 | characters of a string looked into for paths |
| `symlink_hops` | 40 | symbolic links followed resolving one path |
| `json_depth` | 128 (at most 1024) | nesting levels of a settings file read |
| `mcp_line_bytes` | 1048576 (at most 67108864) | bytes of one request line `urzua mcp` reads |
| `gate_walk_files` | 50000 | files walked under the path-gate entries |

`urzua harness limits` prints the values in force; the editor hook reads the same values before it scans
an MCP call. `hook_timeout_seconds` is written
into the installed hook entry, so after changing it run `urzua harness update`; until then `urzua
harness status`, `urzua doctor` and the session-start check report the entry as out of date.

## What it can and cannot promise

The hooks bind an agent that goes through its edit tools. They do not see a shell command that writes
a record (the `post-command` guardrail reports after the fact, and never blocks), `git commit
--no-verify`, a pull request that changes its own workflow, or an agent acting under a person's own
credentials. The instructions block says so to the agent in plain words. CI is the guarantee; the
harness shortens the loop.

## What the hooks run

The hook entries call `urzua harness hook <adapter> <event>`, which reads the agent's own hook event on
stdin, turns it into a neutral request, runs `urzua harness run <event>` and prints the agent's hook output.
A person never needs to run either by hand. `urzua harness run` reads a neutral request as JSON on stdin and
prints a verdict as JSON on stdout:

```text
urzua harness run edit            # judge a proposed edit to a record
urzua harness run session-start   # check the harness can do its job
urzua harness run post-command    # run check on what a shell command changed
```

The request, verdict and adapter layout are specified in [`SPEC-24`](../specs/SPEC-24-the-harness-request-verdict-and-adapter-layout.md),
for anyone writing an adapter for another agent.

## Checking it works

`urzua doctor` reports whether the harness is declared and installed (`harness-config`,
`harness-installed`), which registration is in effect (`harness-registration`: the repository's settings,
the plugin, both or none, as far as the settings files it can read show; it warns when only the repository's settings
register the hooks while `acceptance` or `protected-paths` is on, because a session opened in a parent directory or in
another repository does not load them, so enable the plugin in your user settings), anything an older release left
(`harness-leftover`), and warns when a guardrail is enabled without `outside_writes` declared.
`urzua harness status` should print `"status": "ok"`; its `registration` field says the same as
`harness-registration`.
