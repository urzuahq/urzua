---
default: patch
closes: [BUG-246]
---

With `acceptance.in_session: ask`, a session started in one repository can now approve a gated move in another governed repository by answering urzua's question. Before, the question hooks looked the challenge up in the session's repository, so the answer was refused or recorded nowhere and the move could not be made from the session. The question now ends with `Repository: <root>`, naming the repository whose gate asked, and the approval is kept there.

`urzua doctor` now warns when only the repository's `.claude/settings.json` registers urzua's hooks while `acceptance` or `protected-paths` is on. An agent session opened in a parent directory or in another repository never loads that file, so its edits to this repository's records go unjudged. Enable the urzua agent plugin in your user settings so every session loads the hooks.
