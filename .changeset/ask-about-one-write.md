---
default: patch
closes: [BUG-314]
---
With `acceptance.in_session: ask`, the person is asked about an agent's gated move only when no other gate covers the file the write lands on. Before, a record that is a link, or a hard link, to a protected file asked about the record alone, and a yes wrote the protected file. Such an edit is now refused, and the refusal names the other file.
