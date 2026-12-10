---
default: patch
closes: [MILE-401]
---
A `field_formats` entry can declare `whole_value: true` to judge the field's value as one string instead of each comma-separated element, so a `max_length` on a prose `description` counts the whole text and a `pattern` is not broken by the part after a comma. Fields without it keep per-element judging.
