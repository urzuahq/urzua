---
Stable-Id: 01M8J93HX7QTWMCND5JS4GQE3C
Status: Fixed
Found-in: "urzua 0.4.15 (harness bundle 0.4.13), the editor hook on an MCP tool call, reported on 2026-11-28 and reproduced on main by a unit test"
Realized-by: test:rust/crates/urzua-cli/src/harness/hook/claude_code/text.rs#a_value_whose_fifth_byte_is_inside_a_character_is_read_not_a_panic@sha256:9688a3327866296e8c13321468ed1a80982419387c3fdb50f091181f35eb3cb6
---
# 239 — The editor hook crashed on an MCP input line whose fifth byte falls inside a multi-byte character, so the call was refused unjudged

## What was wrong

An MCP tool call whose input held a line starting with multi-byte characters (`▪▪▪ urzua            blog/  start/  github↗`) made the editor hook fail with "byte index 5 is not a char boundary; it is inside '▪' (bytes 3..6)". The call was refused as not judged. `as_paths` (`rust/crates/urzua-cli/src/harness/hook/claude_code/text.rs`) tested for a `file:` prefix with `value.len() >= 5 && value[..5]`. That slices by bytes and panics when byte 5 falls inside a character. Any string of five bytes or more whose fifth byte is not on a character boundary crashed the hook, so the panic did not need a line break or a path to trigger it.

The fix reads the prefix with `value.get(..5)`, which yields nothing in that case. Such a value is then read like any other non-URL string.

## Why nothing caught it

Every test of `as_paths` used ASCII input. The length guard reads as if it made the slice safe, but it counts bytes, not characters. No other byte slice in the harness's text readers has the same shape: the others slice at a position found by searching for an ASCII character, which is always a boundary.

## References

The test named in `Realized-by`, observed failing on main with the reported message before the fix.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-28 | Filed as Fixed, with the fix and its test in the same pull request. | **structural** |
