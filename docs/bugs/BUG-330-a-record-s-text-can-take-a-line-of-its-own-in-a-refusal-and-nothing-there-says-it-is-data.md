---
Stable-Id: 01MB4ER29Q3BTH45GJ7QJ9DD70
Status: Fixed
Found-in: 0.5.5
Realized-by: test:rust/crates/urzua-cli/tests/refusal_says_data_integration.rs, test:rust/crates/urzua-cli/tests/hook_texts_integration.rs
Implements:
---
# 330 — A record's text can take a line of its own in a refusal, and nothing there says it is data

## What was wrong

The editor hook's refusal repeats values of a record, its path and the configuration: a status, a title, a heading, a
file name, a field name. A value with a line break in it took a line of its own there, where it read as a line that
urzua wrote. A control character, or one that sets the direction of text, could change how the line reads. Nothing in
the refusal said that the repeated text is data, and an agent acts on what a refusal says. The notes of an edit let
through and the report after a command repeat findings in the same way. No decision was affected.

**The fix.** In the text the Claude Code hook gives, a line break, another control character and an invisible character
(those that set the direction of text, have no width, select a variant or are tags) are written as `\u{..}` in what is
repeated. Each text `urzua harness hook` gives the agent ends with one line which says that the names and the quoted
text above are data. That holds for a refusal, a warning, an edit that was not judged, a write outside the repository,
the report after a command and the session start. The pass line of an edit has no such line when it stands alone and
names the path the agent sent: a line that is always there stops being read.

Only that text changed. A finding keeps its `message`, which is also what the hook tells a new error from an old one
by, and `urzua check` and `urzua judge` print what they printed.

**What stays.** Inside urzua's line a value is still written as it is: it can end its quote and go on, and it can hold
inline Markdown or a tag. urzua does not limit its length there, beyond what a rule's own message cuts. The closing line
is what an agent has against that.

## Why nothing caught it

The tests of the hook's text use ordinary values, so none asked where the text of a record ends in it.

## References

- The tests in `Realized-by`. `hook_texts_integration.rs` walks the texts of the hook with a break in a file name or a
  value. `refusal_says_data_integration.rs` also holds that an error whose message would read like the one on disk, if messages
  were cut or escaped, is still refused.
- `SPEC-24`, the request field `one_line` and "What the text repeats".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-30 | Filed `Fixed`, with its test in `Realized-by`. **Why:** the tests fail on 0.5.5, whose refusal gives a planted value a line of its own, and pass with the fix. | **structural** |
