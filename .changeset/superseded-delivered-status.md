---
default: minor
closes: []
---
A record type can declare a terminal status for a delivered record whose work a later decision replaced, with `statuses.delivery.items.superseded: {status, waiver_category}`. The engine names neither value, and a type that omits the key behaves as before. `urzua fix --apply` moves a record at a `success` status to it when every Done-means item is waived with that category, and `urzua check` reports an error no waiver silences on a record that states it while any item is unmet, resolved or waived for another reason, or while it has no items. The status counts as finished, so a dependent is not blocked by it. The configuration is refused at load when the status is not a declared `success` status, is in `not_done`, the category is not declared, or `transitions` has no edge to it from another `success` status.
