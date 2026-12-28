---
default: patch
closes: [BUG-326]
---
The gate action takes `as-of`, a date (`YYYY-MM-DD`) to judge the records by instead of today, for a job that checks a frozen set of records such as the checkout of an old release tag. The run prints a notice naming the date, and a value that is not a calendar date, or is in the future, fails the gate as not run. Without it nothing changes. Do not set it on records that still change: it hides every claim and waiver that has expired since that date.
