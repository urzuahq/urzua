---
Stable-Id: 01M9XGHZJNZTTHRAN8EM3SYSWP
Status: Open
Found-in: 'filing the follow-ups to MILE-430 and MILE-431, after PR 818 moved string literals into consts to get a symbol to resolve'
Realized-by:
Implements: MILE-357
---
# 291 — The locator resolver cannot find a function's end when a string literal inside it holds a brace

## What was wrong

`urzua explain path#name` cannot close a function whose body holds a string literal with an unbalanced
`{`: `brace_balanced` counts braces inside string literals, so the depth never returns to zero. The record
that pins the function falls back to a line range, which goes stale whenever a line above it moves.

Reproduced with a throwaway file `zz_throwaway.rs` holding

```rust
fn garbage_fn() {
    let s = "garbage{";
    assert!(s.len() > 0);
}
```

and `urzua explain zz_throwaway.rs#garbage_fn` (urzua 0.4.26, the repository's `rust` resolver, `end: brace_balanced`):

```text
{
  "status": "not-run",
  "error": "'zz_throwaway.rs#garbage_fn' does not resolve: the end of the item is not found (its end kind never closes before the end of the file or its container)",
  "error_kinds": [
    "usage"
  ],
  ...
}
```

PR 818 worked around it for three tests by moving the literals into consts above each function; the
engine is unchanged, so any new test whose literal holds a brace hits it again.

## Why nothing caught it

The resolver tests use sources whose braces are all structural. Nothing plants a literal, a comment or a
char holding a brace, so a `brace_balanced` that ignores string syntax passes every test.

## References

- `rust/crates/urzua-core/src/locator/tests.rs`, the resolver tests.
- `MILE-357`, the line-range pins that name a symbol where a resolver can find one.
- PR 818, which moved the literals to consts rather than change the engine.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial bug record, `Status: Open`. No fix and no test yet; the engine is not changed here. | **structural** |
