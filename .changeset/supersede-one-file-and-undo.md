---
default: patch
closes: [BUG-327]
---
`urzua supersede --apply` no longer overwrites an edit another program saves while it runs, as far as it can see one. It writes two records and puts the first back when the second cannot be written. It now does that only where the first still holds what it wrote. Otherwise it leaves that record as it is, exits 1 with `partial-failure`, and says which record is changed and what to do; before, it overwrote the edit and said "neither record is changed". A record that changed after the command read it is refused, not overwritten. If another program saves over a record after it was written and takes the command's edits out, the run is `partial-failure` and names that record; before, it said `applied`. An edit saved in the moment between a check and the write is still lost, and a save after the command's last look at the files is not seen.

Two records that are one file, one a symbolic link to the other, are refused even with `identity.record-symlink-escapes: off`. Before, both writes were reported `applied` and the record said it was replaced by itself.

On `partial-failure`, `writes` now lists only edits the files hold, where it listed those of both records.
