---
default: minor
closes: [MILE-381]
---

A record type can declare `field_formats`: for each declared field, a `pattern` its value must match, a `forbid_pattern` it must not match and a `max_length` in characters. The rule `field.value-format` reports a value that breaks one, naming the field, the value and the declaration; it is on at `error` wherever a type declares `field_formats` and `not-enabled` elsewhere, so a configuration without the key reports as before. Each element of a comma-separated or list value is judged, so a length limit on prose that holds a comma applies to each part. A blank, placeholder or pending value is left to `field.quality` and `field.pending`. An invalid pattern, or a field the type does not declare, is a load error naming it.
