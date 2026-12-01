---
Stable-Id: 01M8RD96Q894W8QVR6Z7YMT1GN
Status: Fixed
Found-in: "urzua harness on 2026-12-01, a session started in this repository editing a record in another governed repository under in_session: ask and bypassPermissions; reported through the org orchestrator and checked against the code the same day"
Realized-by: test:rust/crates/urzua-cli/tests/harness_ask_question_integration.rs#a_session_in_one_repository_approves_a_gated_move_in_another@sha256:fa383572180f7d380423185ed370759a1ab5ce6593cbe951827929bdd6c8e989
---
# 246 — A challenge issued by another governed repository cannot be answered: the question hooks look it up in the session repository's store

## What was wrong

A session started in one governed repository edited a record in another, moving an ADR there to `Accepted`. The edit hook judged the edit by the repository that holds the file (AGENTS.md: "an edit is judged by the session's repository and by every governed repository that holds the file"). That repository refused the move and issued a question. `harness/run/ask.rs` saved the challenge in that repository's store: `question::store(j.repo_root)`, `<git common dir>/urzua/approvals`.

The agent then asked the question as instructed. The question and answer hooks (`urzua harness run question` / `answer`, `question::run_event` in `harness/run/question.rs`) open the workspace from the hook input's `project_dir` and `cwd`, which belong to the session's repository. They look the nonce up in `store(&ws.repo_root)`, find nothing, and refuse with "it names no open urzua challenge". The person cannot answer: the question is refused before it is shown. Under `bypassPermissions` no permission prompt shows either, so a move the person may want is blocked with no way through. The refusal is correct. Only the answer path is broken.

Where the session's repository does not itself use `in_session: ask`, or uses no urzua at all, the hooks return without a word instead: the question is shown, the answer is recorded nowhere, and the retry is refused again. The person still has no way through.

A second case was reported the same day. A session whose project directory is a parent directory, not the repository, never loads the repository's `.claude/settings.json`. So none of urzua's hooks run, and an agent's edit moving a record there to `Accepted` goes through unjudged. `urzua doctor` reported this registration as `ok`, with the note "the hooks run for a session the agent opened in this repository". An unjudged gated edit is a hole in the guardrail, not only friction.

## Why nothing caught it

The challenge tests in `question.rs` and the harness integration tests issue and answer a challenge in a single repository. No test starts a session in one repository and edits a record in another, which is the case where the issuing store and the session store differ. No test starts a session outside every repository either. Doctor treated registration through the repository's settings as sufficient, though it covers only sessions opened in the repository.

## The fix

The question now ends with ` Repository: <root>`, the root of the repository whose gate issued it. The hooks on the question tool find the challenge in that repository's store, provided it is a governed git repository with `acceptance` on and `in_session: ask`; the session's repository is no longer consulted. The edit that consumes the approval still reads only the store of the repository judging it, so a question naming some other repository finds no challenge and approves nothing.

`a_session_in_one_repository_approves_a_gated_move_in_another` covers four sessions, each editing a record of a second repository: one outside every repository, one in a repository that asks, one in a repository that does not, and one in a repository with no urzua. In every case the edit is judged and challenged by the record's repository, and the approval goes through. It failed on the old code, with no approval recorded.

The engine already judged an edit by every governed repository holding the file, whatever the session's directory. What a session outside the repository lacked was the hooks themselves. Hooks that load in every session (the agent plugin enabled in the user's settings) close that gap. `urzua doctor` now warns when only the repository's settings register the hooks while `acceptance` or `protected-paths` is on, and says to enable the plugin. `status_says_which_registration_is_in_effect_and_never_claims_a_plugin_it_cannot_see` asserts the warning, and that it clears once the plugin is enabled.

A repository path the question cannot show exactly (a control or invisible character, a run of spaces) is refused when the challenge would be issued, with a reason, instead of producing a question no hook can find. A path with a quote is shown as it is (`a_repository_path_with_a_quote_can_be_approved`). `a_question_naming_another_repository_records_nothing` covers a question rewritten to name another repository.

## References

- `rust/crates/urzua-cli/src/harness/run/ask.rs`, where the challenge is saved under the judging repository's root.
- `rust/crates/urzua-cli/src/harness/run/question.rs`, `run_event`, where the store is taken from the session's workspace.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** reported through the org orchestrator from a session on another machine; the store mismatch confirmed in `ask.rs` and `question.rs` the same day. | **structural** |
> | 2026-12-01 | `Status: Fixed`: the question names the issuing repository and the hooks look the challenge up in its store; the test named in `Realized-by` failed before the fix and passes after. **Why:** the fix ships in the same pull request, filed already `Fixed` as AGENTS.md asks. | **substantive** |
> | 2026-12-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/harness_ask_question_integration.rs#a_session_in_one_repository_approves_a_gated_move_in_another@sha256:122674f41054 Reason: First pin of the regression test that fails on the old code and passes with the fix **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-01 | Second case added: a session opened outside the repository loads none of its hooks; doctor now warns and the regression test covers a session outside every repository. **Why:** reported through the org orchestrator the same day: "The judging and challenge have to work whatever the session's project directory is." | **substantive** |
> | 2026-12-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/harness_ask_question_integration.rs#a_session_in_one_repository_approves_a_gated_move_in_another` (lines 367-425) 122674f41054 -> fa383572180f. Reason: Read the diff: the regression test gains a session started outside every repository, the reported second case; the assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
