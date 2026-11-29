---
default: minor
closes: []
---

`urzua explain` on a record file, or on a record id such as `ADR-12`, and each record in `urzua export --format json` now list `evidenced_by`: every test or file that cites the record, from its own `Realized-by` locators and from the `Verifies:` comments under `test_paths` that name it, each with its path, line, tier and source. A new opt-in rule, `evidence.accepted-uncited`, reports a record of the types and statuses you declare that nothing cites at the evidence tiers you list (`tiers`, required; `statuses` defaults to each type's declared `success`). Its population shows how many records matched, so a declaration that matches none reports eligible 0 instead of passing.
