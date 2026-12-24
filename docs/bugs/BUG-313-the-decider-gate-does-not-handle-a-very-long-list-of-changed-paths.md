---
Stable-Id: 01MAKEV1NVSW5NVG9QBTV7CX3G
Status: Fixed
Found-in: 'a review of the gate script'
Realized-by: code:.github/scripts/base-authority-gate.sh@sha256:57e12f714320507cee9013222c6afb48f162d67fb9529065f5d893b09dd4de39, test:.github/scripts/base-authority-gate.test.sh@sha256:95c212fee414caaa32e897d5c6ebf2f465b5161029b6e73cab2a05433021ad32
Implements:
---
# 313 — The decider gate does not handle a very long list of changed paths

## What was wrong

`base-authority-gate.sh`, the script behind the `decider gate` check, passed the list of changed paths through `jq`,
which has limits on the length of an argument and changes some long raw text. On a very long list the comparison of
findings with changed paths was not reliable. The longest list in this repository's history is far below the argument limit,
and no path in it has a non-ASCII character.

## Why nothing caught it

The script's planted cases changed one file with a plain name.

## The fix

The shell reads the paths and compares them byte for byte with each finding's file. A report whose findings are not a
list of objects that name a rule, or that cannot be read, fails the gate with exit 2.

## References

- `BUG-265`, `BUG-295`: why the gate is judged by the base branch's own script.
- `SPEC-20`, "decider gate".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed `Fixed`, with the script's planted cases in `Realized-by`. **Why:** a review found that the script was tested on short lists of plain names only. | **structural** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: code:.github/scripts/base-authority-gate.sh@sha256:57e12f714320, test:.github/scripts/base-authority-gate.test.sh@sha256:95c212fee414 Reason: the script compares changed paths byte for byte in the shell and fails on findings it cannot read **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | What the bug allowed, stated in full; the sections above were kept brief until the fix was on main. A pull request with more changed paths than one program argument holds (128 KiB of names) made the gate find nothing and pass, so a change to a path only the maintainer may approve had a green `decider gate` without that approval. In a list over about 4 KB, a changed path with a non-ASCII character could also hide that its record was unreadable, and the gate passed. Neither was used: the longest list in this repository's history is 22,596 bytes (pull request 433), and no path has such a character. A merge still needed someone with write access. **Why:** the maintainer's answer to "Say plainly in urzua's public bug record how serious the approval-check bug was?" (decision 5278, 2026-12-24): "Yes", in chat: "I agree with, uh, the two questions I say yes to both of those." | **substantive** |
