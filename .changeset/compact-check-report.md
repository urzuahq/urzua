---
default: minor
closes: []
---
`urzua check --form compact` prints its report as one line of JSON for an agent: the findings in full with the ones that block first, and the rules, the waived findings and the notices as counts, with one example of each kind of notice. `check: {form: compact}` in the configuration makes it the default and `--form full` overrides it. The full form stays the default and is unchanged. A script that reads `rules_executed` needs the full form.
