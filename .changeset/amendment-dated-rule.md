---
default: minor
closes: []
---

New opt-in rule `section.amendment-dated`: in a record at a decided status, a `##` heading that matches `amendment_marker` must also match a dated form from `appendable_sections`. Unlike `section.decided-body-changed`, it reads the file as it stands, so an undated amendment already in the corpus is reported with no `--base`. Its population reports `matched_headings`, and a run that examined decided records but matched none of their headings warns, so a mistyped `amendment_marker` is not read as a clean corpus.
