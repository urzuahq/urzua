# `urzua judge`

```text
urzua [--config <path>] judge < query.json
```

`judge` answers one question: may this proposed write happen, must a person say yes first, or is it
refused? It reads one judge query on stdin and prints one judge report, in the shapes of the published
agent CLI contract's RFC-7 (`urzuahq/agent-cli-kit`, schemas `query`, `judge-report`, `verdict` and
`needs-finding`, vendored for the tests from the tag in
`rust/crates/urzua-cli/tests/fixtures/agent-cli-contract/judge/VERSION`). It is the command the agent
harness and a judge such as garita call instead of the `urzua harness` subcommands (`MILE-431`,
`ADR-109`).

The verdict comes from the same code as the editor hook's (`urzua harness run edit`, `SPEC-24`), one
path at a time, so the two cannot disagree; the findings come from `check --stdin-path`, with `--at
<base>` when `base` names a commit (`MILE-399`).

## The query

```json
{
  "schema": 1,
  "query": "judge",
  "base": null,
  "person": "alice",
  "paths": [
    { "path": "docs/adr/ADR-1-a.md", "content": "LS0tClN0YXR1czogQWNjZXB0ZWQK..." }
  ],
  "actor": "agent",
  "ask": { "available": true, "why_not": "" }
}
```

| Key | Meaning |
|---|---|
| `schema` | The integer 1. |
| `query` | `judge`. A `policy` query is not answered: `not-run`, `usage`. |
| `base` | A full commit id, or null. A commit is judged as `check --stdin-path --at` judges it: the configuration, the authority table and each record's current state are read from a checkout of that commit, never from the work tree. Null judges against the work tree, as the editor hook does; this is urzua's own extension, since RFC-7's `base` is always a commit. A ref name, a short id or an id that names no commit here is `not-run`, `usage`. A caller such as the harness kit or garita must send a full commit id as `base`: with `null` the configuration is read from the work tree, so a gate an agent removed there is not applied. That matches the editor hook and is intended for work-tree mode. |
| `person` | The forge login of the person attached to the session, or null. Echoed, and used only to decide whether an `ask` stands (below). |
| `paths` | Each path relative to the repository's root, once, with `content`, the standard base64 of the full file the write would leave. The content must be UTF-8. |
| `actor` | urzua's own (`SPEC-24`): absent or `agent`. Anything else, `human` included, is `not-run`, `usage`: `judge` judges an agent's proposed edit, and a person edits outside the harness, so a caller cannot switch the agent gates off by saying it is a person. |
| `ask` | urzua's own (`SPEC-24`): `{available, why_not}`, whether the host will show the person a prompt. Read only under `acceptance.in_session: ask`. `question: true`, the question route, is refused: it stores a challenge, and `judge` writes nothing. |

**Strict in.** Any other key, a path given twice, an absolute path or one with `..`, content that is
not standard base64, and an empty `paths` are `not-run` with `error_kinds: ["usage"]`, exit 2.

**No override.** A query carrying `override`, or a run with `URZUA_HOOK_OVERRIDE` set, is `not-run`,
`usage`, exit 2, and nothing is written: an override is a person's act, through `urzua harness run
edit`, which records it in the override log. A reader of RFC-7 treats `not-run` as `refuse`.

## The report

```json
{
  "status": "fail",
  "blocking": true,
  "findings": [
    { "rule": "status.decider-group-needed", "severity": "info", "file": "docs/adr/ADR-1-a.md",
      "message": "...; it needs a login in the decider group 'maintainers' (alice)",
      "detail": { "group": "maintainers", "logins": ["alice"], "authority_rev": "5d41402a..." },
      "needs": { "group": "maintainers", "logins": ["alice"], "resolved_at": "5d41402a..." } }
  ],
  "examined": { "paths": 1, "records": 1 },
  "notices": [],
  "verdict": {
    "schema": 1, "kind": "refuse",
    "bound": [ { "path": "docs/adr/ADR-1-a.md", "sha256": "9f86d081..." } ],
    "base": null, "person": "alice", "whom": [], "why": [],
    "reasons": [ { "rule": "harness.acceptance", "path": "docs/adr/ADR-1-a.md",
                   "message": "urzua harness (acceptance): refused. ..." } ]
  },
  "harness_verdict": { "verdict": "block", "path": "docs/adr/ADR-1-a.md", "message": "...", "findings": [] },
  "schema_version": 1,
  "next_action": null, "next_action_argv": null, "next_action_reason": null, "next_action_inputs": []
}
```

- `findings` are `check --stdin-path`'s for each governed path. `status.decider-group-needed`
  (`MILE-391`) carries `needs: {group, logins, resolved_at}`, `resolved_at` being the commit the
  authority table was read from (`base`, or `HEAD` when `base` is null); without a full commit to name
  it is printed at `error` with no `needs`, as RFC-7 section 6 says.
- `examined` counts the `paths` asked and the `records` a check examined; a path no record type governs
  is judged by the gates alone and is not a record.
- `verdict` is RFC-7's. `bound` holds each path and the sha256 of the bytes urzua decoded and judged.
  `base` and `person` are echoed.
- `harness_verdict` is the `SPEC-24` verdict `urzua harness run edit` gives the same edit, for the path
  that decided the call (the first of the strictest).
- `status` is `fail` for `ask` and `refuse`, else `ok`, or `findings-present` when a finding was listed.
  `blocking` is true exactly when `kind` is not `allow`.

### From the editor hook's verdict to `kind`

| `harness_verdict.verdict` | `kind` |
|---|---|
| `allow`, `allow-with-warnings`, `not-governed`, `allow-unjudged` | `allow` |
| `ask` | `ask`, when `person` is not null and is in every group a needs-finding names; otherwise `refuse`, with the reason |
| `block` (and anything else) | `refuse`, with a reason for each finding, or the refusal's own message under `harness.<guardrail>` |

The call's `kind` is the strictest of its paths. An `ask` lists each group in `whom` (`source:
"urzua"`) and each needs-finding in `why`; a `refuse` lists every reason, not the first.

### Links, and which tree judges

The file a write reaches is always found in the work tree, where the write lands. With a commit
`base`, `judge` takes the path as written, the path its symlinks resolve to, and every protected or
gated file it is hard-linked to (found in the work tree against the base's configuration), and judges
each of them in the checkout of `base`; the strictest verdict stands. So a symlink or hard link in the
work tree to a protected file, or to a record moved into a gated status, is refused with a commit
`base` exactly as with `null`, and as the editor hook blocks it. Only the configuration, the authority
table and the records' committed state come from `base`.

### Who is asked

The editor hook's `ask` (in `harness_verdict`) names the decider from the local identity: the verified
`gh` login, else `git config user.name`, which must be a login of the gate's group. `judge` keeps that
check, since the verdict is the hook's own, and adds RFC-7's: the query's `person` must also be in every
group the needs-finding names. `judge` therefore returns `ask` only when both hold, and `refuse`
otherwise. The query's `person` is what the caller binds the answer to, so it decides whom `ask`
names; the local identity check stays so that `judge` is never less strict than the hook.

### `bound` and the receipt

On `ask` the hook approves the file with its receipt row added (`harness_verdict.content`), while
`bound` hashes the bytes the query sent, which have no receipt. `judge` builds no receipt and binds
nothing else: a harness that writes `harness_verdict.content` writes bytes `bound` does not cover. The
question route through `judge` (`MILE-435`) is to settle which bytes an answer binds.

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | `allow` |
| 1 | `ask` or `refuse` |
| 2 | `not-run`: bad input, an override asked for, a configuration that does not load (`config`), or no repository (`environment`) |

## Read-only

`judge` writes no file in the work tree, no override-log row and no question challenge. A commit
`base` checks the commit out into a temporary directory, as `check --at` does, and removes it; `check
--stdin-path` keeps its scope index in the git directory, as it does for the editor hook. `describe`
lists `judge` with `profile: gate`, `safe: true` and `stdin.format: json`.
