---
default: patch
closes: [BUG-314]
---
With `acceptance.in_session: ask`, the person is asked about an agent's gated move only when the write has no other gated name. Before, a record that is a link, or a hard link, to a protected file or to another gated record asked about the first alone, and a yes wrote the other. Such an edit is now refused, and the refusal names both.
