---
default: minor
closes: []
---
`urzua check` reports `status.decider-group-needed`, at `info`, for every status move an `authority` status gate names: its `detail` carries the record, the status field, `from` and `to`, the gate, the decider group and that group's logins, and `authority_rev`, the commit the table was read from. The logins come from a committed table, never from the change: the merge base under `--base`, the commit `--at` names under `--stdin-path`, and `HEAD` under `--stdin-path` without `--at`. It never blocks and does not judge who approved; `diff.decider-required` is unchanged.
