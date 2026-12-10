---
default: patch
closes: [BUG-257]
---

`urzua harness record done` given a record id (`MILE-381`) now says the argument matched no record and that it takes the record's repo-relative path, instead of reporting that the engine computed no value and sending you to add evidence that is already there.
