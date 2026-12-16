# The MCP server

`urzua mcp` is a read-only [Model Context Protocol](https://modelcontextprotocol.io) server. It lets an
AI agent read your records, findings and relations without a shell. It is a transport, not a new
capability: every tool returns the report that the matching command already prints. It has no tool that
writes, and nothing in it can change your repository.

## Register it

Registration is your act, in a file you own. `urzua harness install` does not write MCP configuration.
For a client that reads a `.mcp.json` in the project root:

```json
{ "mcpServers": { "urzua": { "command": "urzua", "args": ["mcp"] } } }
```

Or, with Claude Code, `claude mcp add urzua -- urzua mcp`. Keep the server name `urzua`: the editor
hook of [the agent harness](agent-harness.md) reads an MCP call by its tool name, `mcp__urzua__<tool>`,
and every tool below has a name it leaves alone.

The server serves the repository that holds the directory it was started in. When your client starts
servers somewhere else, pass the repository: `"args": ["mcp", "--root", "/path/to/repo"]`. It exits 2,
with a JSON could-not-run on stderr and nothing on stdout, when it cannot read `.urzua/config.yaml`.
`--as-of` is refused.

## The tools

Every tool is advertised read-only and takes only the arguments listed; an argument it does not
declare is refused, never ignored. A result carries the report as `structuredContent` and the same JSON
as one text block. A failure that `urzua` would report as could-not-run (an unreadable corpus, an unknown
id, an unknown rule) is a result with `isError: true` and `"status": "not-run"`. So is a `urzua_check` report whose `status` is `not-run` because it established nothing (a `paths` entry that names no record): `isError` follows `status`, as the exit code 2 does on the command line. A report with findings is still `isError: false`; read `blocking` for whether the repository would fail its gate, which accounts for `fail_on`.

| Tool | Arguments | Returns |
|---|---|---|
| `urzua_check` | `paths`, `base`, `rules` (all optional) | The `check` report: findings, scope and rules run. `paths` stay inside the repository. See [`check`](check.md). |
| `urzua_list_records` | `type`, `status` (a list), both optional | Each matching record's id, type, path and header fields, without its text, with the keys [`export`](commands.md#export) derives (`title`, `fields`, `state`, `waiting_on`, `ready`, `parent`, `children`, `refers_to`, `referred_by`), computed over the whole corpus before the filter. A filter that matches nothing is a notice. It carries no `roadmap` block: that spans the whole corpus whatever the filter, and is [`urzua roadmap`](commands.md#roadmap)'s. |
| `urzua_show_record` | `id` (required, for example `ADR-23`) | One record: header, sections and complete text, the same derived keys, and the relation edges that touch it, supersession included. An unknown id is an error result. |
| `urzua_get_findings_for_path` | `path` (required) | Which records govern a file, directory or glob: the report of [`urzua explain`](commands.md#explain). |
| `urzua_get_graph` | none | Every relation edge between records: the report of [`urzua graph`](commands.md#graph). |

### What was already rejected or superseded

Ask for the decisions your corpus has turned down, then read why:

1. `urzua_list_records` with `{"type": "adr", "status": ["Rejected", "Superseded"]}`. The status names
   are your own: the server knows none, so use the ones your config declares.
2. `urzua_show_record` with one of the ids. The reasons are the prose of its sections, returned as
   written, and a superseded record's `edges` name the record that replaced it.

## What it does not do

- It writes nothing: no record, no working file, no git object or ref. There is no tool for `new`,
  `fix --apply`, `index --apply`, `migrate`, `reverify`, `waive --apply` or the harness. (Reading a
  repository can make git refresh its own index, and `urzua_check` with `base` can take `.git/index.lock` while it does: git rewrites the index when any tracked file's stat data is stale, not only for one written in the same instant. That is git's cache, not your files.)
- It listens on no port: stdin and stdout only. A request line is read up to 1 MiB.
- It serves tools only: no resources, prompts or sampling.

## Reading records over MCP in this repository

Moved from this repository's `AGENTS.md`, where it was optional advice for an agent working here:

`urzua mcp` is a read-only MCP server over stdio. An agent that registers it can list records, read one with its relations, ask which records govern a path, run `check` and read the graph without a shell. To see what was already rejected or superseded, call `urzua_list_records` with `{"type": "adr", "status": ["Rejected", "Superseded"]}`, then `urzua_show_record`. Register it in your own MCP configuration (`{ "mcpServers": { "urzua": { "command": "urzua", "args": ["mcp"] } } }`); `urzua harness install` does not write it. It has no tool that writes.

The design is `ADR-99` and the contract is `SPEC-26`.
