---
default: patch
closes: [BUG-295]
---
The gate action takes a `skip-rules` input: comma-separated rule ids its `check --base` run leaves out, for a rule a separate required check judges. The run is narrowed with `--rules` to every rule the whole-tree run enabled except those named, so the report's `rules_selected` shows what ran, and an id that is not a rule of the run fails the gate as not run instead of passing. Without the input the gate runs as before.
