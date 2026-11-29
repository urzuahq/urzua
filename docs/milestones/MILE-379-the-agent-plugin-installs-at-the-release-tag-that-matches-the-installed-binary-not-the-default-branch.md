---
Stable-Id: 01M8MGJGTDNS94HHM26TTW1WZZ
Status: Planned
Phase: '2'
Track: integrations
Blocked-on: —
---
# 379 — The agent plugin installs at the release tag that matches the installed binary, not the default branch

## What

A person installing the agent plugin gets the plugin's hooks and commands as they were at a release tag, the one matching the `urzua` binary they installed, rather than whatever the default branch holds. The install instructions in `docs/reference/adopt.md` name that tag.

## Why

`docs/reference/adopt.md` installs the plugin with `claude plugin marketplace add urzuahq/urzua` and names no ref, and `.claude-plugin/marketplace.json` points at `./plugins/claude-code`. The plugin therefore comes from the default branch, while the binary comes from a pinned release (`scripts/install.sh --version`). The plugin holds no logic, but its `hooks/hooks.json` names the events and arguments of `urzua harness hook claude-code <event>`. A change on the default branch that the installed release does not have yet would make the hook fail, and a failed hook refuses edits where a guardrail sets `on_unjudged: deny`. No record decides that the default branch is the intended source. The org's site research found this on 2026-11-29, and the review of it was asked for through the org orchestrator the same day.

## Done means

- `docs/reference/adopt.md` installs the plugin at a release tag, and a test (MILE-266's documented-command test or its own) checks that the tag named there is the release the page documents.
- Either the agent's marketplace install takes a ref and the page uses it, or the record says why it cannot and what replaces it (for example, a plugin that refuses to run against a binary of another version, with the message naming both).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-29 | Filed as Planned. | **structural** |
