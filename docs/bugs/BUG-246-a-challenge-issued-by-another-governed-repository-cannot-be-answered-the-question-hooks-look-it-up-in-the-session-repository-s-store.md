---
Stable-Id: 01M8RD96Q894W8QVR6Z7YMT1GN
Status: Open
Found-in: "urzua harness on 2026-12-01, a session started in this repository editing a record in another governed repository under in_session: ask and bypassPermissions; reported through the org orchestrator and checked against the code the same day"
Realized-by:
---
# 246 — A challenge issued by another governed repository cannot be answered: the question hooks look it up in the session repository's store

## What was wrong

A session started in one governed repository edited a record in another, moving an ADR there to `Accepted`. The edit hook judged the edit by the repository that holds the file (AGENTS.md: "an edit is judged by the session's repository and by every governed repository that holds the file"). That repository refused the move and issued a question. `harness/run/ask.rs` saved the challenge in that repository's store: `question::store(j.repo_root)`, `<git common dir>/urzua/approvals`.

The agent then asked the question as instructed. The question and answer hooks (`urzua harness run question` / `answer`, `question::run_event` in `harness/run/question.rs`) open the workspace from the hook input's `project_dir` and `cwd`, which belong to the session's repository. They look the nonce up in `store(&ws.repo_root)`, find nothing, and refuse with "it names no open urzua challenge". The person cannot answer: the question is refused before it is shown. Under `bypassPermissions` no permission prompt shows either, so a move the person may want is blocked with no way through. The refusal is correct. Only the answer path is broken.

## Why nothing caught it

The challenge tests in `question.rs` and the harness integration tests issue and answer a challenge in a single repository. No test starts a session in one repository and edits a record in another, which is the case where the issuing store and the session store differ.

## References

- `rust/crates/urzua-cli/src/harness/run/ask.rs`, where the challenge is saved under the judging repository's root.
- `rust/crates/urzua-cli/src/harness/run/question.rs`, `run_event`, where the store is taken from the session's workspace.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** reported through the org orchestrator from a session on another machine; the store mismatch confirmed in `ask.rs` and `question.rs` the same day. | **structural** |
