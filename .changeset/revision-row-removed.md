---
default: minor
closes: [MILE-313, BUG-336]
---
`urzua check --base` reports a revision-log row that a record had at the merge base and no longer has, with the new rule `revision-log.row-removed`. The usual cause is a merge conflict resolved by keeping one side. The finding names the row by its columns. A record is matched when it was renamed, or deleted and created again, and a log removed whole is one finding.

The rule is on by default at `error`, so a pull request that drops or edits an old row now fails `check --base`. Put the row back and add another that corrects it, waive the rule for that record, or set the rule's level under `rules:`. Moving a row, changing its padding, updating a link to a record renamed in the same change and giving a row a class the type accepts are not reported. The rule does not run with `--base HEAD` or on a single proposed edit, since a row in your own last commit may still be corrected.

`urzua fix --conflicts` now keeps a row as many times as the side with the most copies has it. Before, a row written twice was kept once.
