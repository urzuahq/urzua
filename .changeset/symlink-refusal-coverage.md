---
default: patch
closes: [MILE-236]
---

`identity.record-symlink-escapes` covers more cases. A declared record directory, or a directory above one, that is itself a symlink is now a blocking finding naming that directory, and so is a tracked link beneath the directory of a type declared `recursive` or `layout: folder`; before, git tracked only the link and the records behind it left the corpus with nothing reported. A tracked entry that git records as a symlink (mode 120000) is refused when a checkout with `core.symlinks` false holds it as a plain file, a record directory or a directory above it included, and the finding names the target git records rather than the plain file. And the rule now runs on `check --stdin-path`, so the editor hook judges an edit at a governed path that is a link at that path and reports the finding, where it used to judge the link's target as an ungoverned file. `urzua doctor` warns (`symlink-refusal-gate`) when the rule is set below `error` in a configuration file that no path gate under `authority.gates` covers, because anyone who can edit that file can lower the refusal; it matches the file against path gates as CI does, case-sensitively.
