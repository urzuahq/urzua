---
default: minor
closes: []
---
`urzua check --form compact` prints its report as one line of JSON for an agent: the findings in full with the ones that block first, and the rules, the waived findings and the notices as counts, with one example of each kind of notice. `check: {form: compact}` in the configuration makes it the default and `--form full` overrides it. It also counts the rules that could not read a record or judged nothing. The full form stays the default, with the same keys and values. One change reaches every report on stdout, the full form too: U+0085, U+2028 and U+2029, which some readers take for the end of a line, are printed as `\u0085`, `\u2028` and `\u2029`, so a report holding one of them has other bytes and the same JSON value. A script that reads `rules_executed` needs the full form.
