---
default: minor
closes: []
---

A `check` finding may carry `detail`, an object of the values its rule computed. `status.delivery-agreement` and `claim.status-agreement` report the record, its stated status, its computed (or claimed) status and, where one exists, the repair command as separate fields on each finding that compares statuses, so a scheduled run restricted to those two rules gives a tool one result to show. `docs/reference/ci.md` has an example workflow.
