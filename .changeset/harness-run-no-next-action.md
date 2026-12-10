---
default: patch
closes: [MILE-372]
---

`urzua harness run` prints its verdict without `next_action`, `next_action_argv`, `next_action_reason` and `next_action_inputs` on every event (`edit`, `session-start`, `post-command`, `question`, `answer`); it still carries `schema_version`. The keys were always `null` there. A reader of the verdict that expected them must treat them as absent.
