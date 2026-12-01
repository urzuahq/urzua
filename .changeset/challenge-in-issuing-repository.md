---
default: patch
closes: [BUG-246]
---

With `acceptance.in_session: ask`, a session started in one repository can now approve a gated move in another governed repository by answering urzua's question. Before, the question hooks looked the challenge up in the session's repository, so the answer was refused or recorded nowhere and the move could not be made from the session. The question now ends with `Repository: <root>`, naming the repository whose gate asked, and the approval is kept there.
