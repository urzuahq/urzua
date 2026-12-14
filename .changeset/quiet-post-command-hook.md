---
default: minor
closes: [MILE-427]
---

The post-command hook no longer tells the agent "NOT judged" after every shell command run from inside a
submodule git cannot open (a worktree whose submodules were never initialised): `git status`
compares a submodule's pointer without looking inside it, so such a command is judged normally and a clean tree prints nothing. A command that genuinely
cannot be judged says so in one line, once per session for each reason, and the protected-path file-cap note
is said once per session too. `harness.guardrails.post-command.output` sets a level (`silent`, `short`,
`verbose`; `short` by default) and the parts `findings`, `detail` and `repeat`. A gated move and a
protected-path change are reported at every level.
