---
default: minor
closes: [MILE-431]
---
`urzua judge` is a read-only command that answers whether a proposed write may happen. It reads one judge query on stdin (the agent CLI contract's RFC-7: `schema`, `query: "judge"`, `base` as a full commit id or `null` for the work tree, `person`, and `paths` with each file's proposed content in base64) and prints a judge report with `status`, `blocking`, `findings`, `examined` and a `verdict` of `allow`, `ask` or `refuse` bound to each path's sha256. The verdict comes from the same code as the editor hook, whose own verdict is nested as `harness_verdict`, and a gated status move lists `status.decider-group-needed` with `needs: {group, logins, resolved_at}`. Exit 0 for allow, 1 for ask or refuse, 2 when it could not run. A query that asks for an override is refused and nothing is written. `urzua describe` lists it as a safe `gate` command reading JSON on stdin; see `docs/reference/judge.md`.
