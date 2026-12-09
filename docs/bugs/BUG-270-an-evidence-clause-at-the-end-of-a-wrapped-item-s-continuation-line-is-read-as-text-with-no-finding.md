---
Stable-Id: 01M9E86BB6TR5CTBHC659VZSF8
Status: Open
Found-in: "Closing MILE-410 in #787: urzua fix --pin found no locator on two wrapped items"
Realized-by:
Implements: SPEC-6
---
# 270 — An evidence clause at the end of a wrapped item's continuation line is read as text with no finding

## What was wrong

A Done-means item whose text wraps onto a second line, with its `— evidence:` clause at the end of
that continuation line, has its evidence ignored. `urzua check` reports nothing, the item counts as
having no evidence, and `urzua fix --pin --ids <record>` fails with "no unpinned locator of a category
--pin pins (code, test)". Reproduced on `origin/main` (46aa3394): adding
` — evidence: code:rust/crates/urzua-cli/src/main.rs` to the end of MILE-415's wrapped last item gives
a clean `check` and that `fix --pin` failure, and joining the item onto one line makes `fix --pin`
offer the pin. Closing MILE-410 in #787 hit it on two items, which had to be unwrapped before they
could be pinned.

## Why nothing caught it

`SPEC-6` rule 2 specifies it: clauses go at the end of an item's first line or on their own final
lines, and "a marker anywhere else, including inside a continuation line or a sub-item, is plain text
and is not parsed." Rule 3 makes the converse, item text that contains `SEP + EV`, a loud shape
finding, but nothing does the same for a `SEP + EV` that ends a continuation line, which is where a
writer who wraps lines at a fixed width puts it. The silence breaks `SPEC-1`'s no-silent-no-op
constraint: evidence the author wrote is dropped with no finding. Fixing it means choosing between
reading such a clause and reporting it as a shape finding, which is a change to `SPEC-6`, so it is
filed rather than fixed in the pull request that found it.

## References

- `docs/specs/SPEC-6-the-milestone-record-type.md`, rules 2 and 3 of the Done-means item grammar.
- #787, where it was found.
> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Open`. **Why:** found closing MILE-410 in #787; reproduced on origin/main. | **structural** |
