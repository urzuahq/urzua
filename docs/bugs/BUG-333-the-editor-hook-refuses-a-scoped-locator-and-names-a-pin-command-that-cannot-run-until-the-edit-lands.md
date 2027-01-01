---
Stable-Id: 01MB7DB9SF42W5H6PACZSMBHP9
Status: Rejected
Found-in: 'an edit of BUG-331 that the editor hook refused twice on 2026-12-31; reproduced on 0.5.6'
Realized-by:
Implements:
---
# 333 — The editor hook refuses a scoped locator and names a pin command that cannot run until the edit lands

## What was wrong

**Closed as a duplicate of `BUG-267`**, which is older and now holds what this record adds. One statement below is wrong:
citing the whole file, pinning it and then moving the pin does not work. `urzua check --base` refuses the moved pin.

An agent that adds a `test:<file>#<name>` locator to a record through the editor cannot follow what the refusals say:

- without a pin, the edit is refused by `embodiment.locator-exists`: "scope given without a pin". The message names
  `urzua fix --pin --apply --ids <record>`
- with a pin typed by hand, it is refused by `diff.pin-changed-unattested`, which says to take the pin off and names the
  same command
- the command reads the record on disk. The refused edit is not there, so it answers "no unpinned locator of a category
  --pin pins (code, test)"

Where the edit also moves the record to `Fixed`, `status.delivery-agreement` refuses it too, since an unpinned scoped
locator counts for nothing.

Two ways round work, and no message names either: cite the whole file, pin it, then move the pin with
`--pin --replace '<file>=<file>#<name>'`, which leaves two rows in the log; or write the record from the shell, where the
hook does not see it, and then pin. The second teaches an agent to go round the hook.

**What a fix has to do.** After a refusal, the next step it names must work on the record as it is on disk. Two ways:
`fix --pin` takes a locator to add and pins it in one step, and the hook's message names that; or the hook lets an
unpinned scoped locator through with a warning and the pin command as the next step, while `urzua check` still refuses
it. The first keeps the hook as strict as it is.

## Why nothing caught it

Each message is right for a record that is already on disk, which is how `urzua check` reads it and how the tests try it.
No test takes the editor hook's refusal and runs the command it names.

## References

- `SPEC-8`, `fix --pin`; `SPEC-24`, the editor hook's verdict; `ADR-74`, scoped pins.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2027-01-01 | Filed `Open`. **Why:** found in the first day's count of the editor hook's refusals; both refusals and both ways round were reproduced on 0.5.6. | **structural** |
> | 2027-01-01 | `Status: Open` → `Rejected`, as a duplicate of `BUG-267`; the text names the statement that was wrong. **Why:** the defect is real and was already recorded on 2026-12-09; the pin-then-move way had not been tried against the base. | **substantive** |
