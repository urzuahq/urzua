---
default: minor
closes: [MILE-254]
---

A record type may declare `recursive: true`, so its records can live in folders beneath its `dir` (and each `extra_dirs` entry), for example by year or by team, without listing every folder. All of the folders share one id namespace: the same number in two folders is an `identity.collision` finding, and `urzua new` numbers past every folder, on other branches and in sibling worktrees too. `urzua new <type> --in <folder>` writes the record into a chosen folder the type owns and refuses any other folder. A recursive directory that contains another declared directory is a configuration load error. A type that does not declare `recursive` behaves as before.
