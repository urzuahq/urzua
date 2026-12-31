---
Stable-Id: 01MB6727XYYZ0309ZFQ6KG5QVB
Status: Fixed
Found-in: "0.5.6"
Realized-by: test:rust/crates/urzua-core/src/rules/filename.rs#a_line_that_opens_no_code_block_does_not_move_the_title@sha256:c3117027cf192b6f51b0989ba96b98e62c8164dcd9accac3a4c5ad669fe281b7, test:rust/crates/urzua-core/src/section.rs#a_line_that_starts_with_an_inline_span_of_three_backticks_opens_nothing@sha256:a89db9aa63f008ce89c7a56d22bfd62d8bfe797c8baf54397f722ee1681fa498, test:rust/crates/urzua-core/src/section.rs#an_indented_fence_ends_with_the_lines_indented_under_it@sha256:dec9467c4f5b908ebdfd658130cd29c9b56038fa1f73b7ca518ae51da036285a
Implements:
---
# 332 — A line that opens no code block can hide a record's title, section content or revision log

## What was wrong

Two lines were taken for the start of a code block that are not one:

- a line that starts with an inline span of three backticks, such as ```` ```urzua check``` runs the linter. ````
- a fence indented by four spaces or a tab, which is indented code outside a list.

The next real fence then closed the block that was never open, so what is inside a real code block was read as the
record's text, and what follows it was not read. On 0.5.6 `filename.title-consistency` reported "the H1 title '9.
install the thing' claims 9" for a line of a code sample, and "no H1 title found" for a record with a title.

Eight places read fences, each with its own code. Only the reader of headings had it right:

| What was read | Inline span | Indented fence |
|---|---|---|
| the title | wrong | wrong |
| the revision log, a place for a new log, conflict markers | wrong | wrong |
| the content of a section, for `section.shape` and the citation rules | wrong | wrong |
| ticked and unticked checkboxes | wrong | wrong |
| ids cited in prose | wrong | right |
| Markdown links | wrong | right |
| the items of a checklist | wrong | right |

So a citation, a link or an item after such a line was not checked, and a revision log after one was reported missing.

**The fix.** All of them use the reader of headings (`Fences` in `rust/crates/urzua-core/src/section.rs`), which knows
the list items and blockquotes a line sits in. A fence ends with the item or quote that holds it, so it takes nothing
after it. Fence marks indented as code are skipped with the lines indented under them. `SPEC-2`, "Code blocks in a
record", says where this differs from CommonMark, always to keep a finding.

A closing line further left than the list item closes the fence. One that is four columns or more to the right of the
opening line does not. In a record that relied on it, the block runs on, as it does where the record is shown. `SPEC-2`
lists the shapes that still hide what follows. A generated test (`rust/crates/urzua-core/src/section/fence_shapes.rs`)
reads some 390,000 combinations of list, indent and closing line, and fails when one outside that list hides anything.

**What stays.** The comparison of an installed harness file with what the install wrote
(`rust/crates/urzua-cli/src/harness/lock.rs`) reads fences in its own way. It reads files urzua wrote, not records, and
its hashes are stored in the lock of every installation. A sample log
whose lines are indented two columns or more short of the list item that holds it is still taken for the record's log.

## Why nothing caught it

The fixes of BUG-30 looked at how a fence closes, on fences that were real. No test had a line that looks like a fence
and is not one. Each reader was written on its own, so the check for a backtick in the info string, which the reader of
headings had, reached no other.

## References

- The tests in `Realized-by`, the tests beside each reader, and the acceptance corpus `corpus-bb`.
- BUG-30: the title rule's first two faults with fences.
- `SPEC-2`, "Code blocks in a record".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-31 | Filed `Fixed`, with its tests in `Realized-by`. **Why:** found by reading BUG-30 before release 0.5.6 and reproduced on 0.5.6; the tests fail with the old reading of a fence and pass with the fix. | **structural** |
> | 2026-12-31 | The fix and what stays are described as changed after review: a fence ends with the list item or quote that holds it. **Why:** the first fix hid the items after a fence nobody closed, and took a quoted sample log in a list item for the record's log; both reproduced, with tests that fail on it. | **substantive** |
> | 2026-12-31 | The fix says when a closing line at another column closes a fence, and names the generated test. **Why:** review found that a fence in a list item closed at the left margin hid every item after it; the test fails on that reading. | **substantive** |
