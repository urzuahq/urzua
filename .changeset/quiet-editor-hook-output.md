---
default: minor
closes: [MILE-426]
---

The editor hook says much less about an edit it judged. A passing record edit is one line for the agent, `urzua: <path> ok (<n> rules ran)`, in place of a paragraph that listed every rule a single-record edit cannot judge; each warning is one line and goes to the agent alone, not also to the person; a block lists its findings with one line on what to do. On a record with a few info findings this takes the hook's output from about 10 KB to under 200 bytes. A new `harness.guardrails.editor-hook.output` mapping sets how much it says: `level` is `silent`, `short` (the default) or `verbose` (the earlier, full report, also shown to the person), and `pass_line`, `rules_ran`, `skipped_rules`, `warnings`, `info`, `blocking_detail` and `system_message` each override the level. No setting hides a block or an edit urzua could not judge, and `urzua check` still reports every rule. A configuration that wants the earlier output sets `output: {level: verbose}`.
