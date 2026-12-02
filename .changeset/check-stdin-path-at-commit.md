---
default: minor
closes: [MILE-399]
---

`urzua check --stdin-path <path> --at <rev>` judges a proposed record against a commit instead of the work tree. The configuration, its `authority` table, the record's committed copy and every record it links to are read from the commit `<rev>` names, so a caller that judges a pull request can run it once at the merge base and once at the tip and get each commit's answer, whatever the work tree holds. The report's `scope.at` names the full commit id, and a path missing from that commit is reported as not in it. `--at` needs `--stdin-path` and cannot be combined with `--config`; without it, `--stdin-path` behaves as before.
