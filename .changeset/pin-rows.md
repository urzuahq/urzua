---
default: minor
closes: [BUG-267, BUG-275, BUG-334]
---

# Evidence goes into a record in one command, and a pin must match a version of its file

- **`urzua fix --pin --apply --ids <record> --add 'code:src/a.rs#f'`** adds a locator to a record and pins it in the same write, in the evidence field or, with `--item N`, in a `Done means` item. Before, the editor hook refused a scoped locator without a pin and named a command that could pin only a locator already in the record. The refusal and the findings name this command, and say that a status that rests on the evidence is a second edit.
- **`fix --pin --replace`** on a locator that has no pin names the command that pins it first. `--remove` says to take the locator out by editing the record.
- **`diff.pin-changed-unattested` follows the rows a change writes one after the other.** A pin first written, re-pinned, moved or removed on the same branch passes when the rows lead from the base to the head. Before, a first pin that was then moved, and a re-pin that was then moved or removed, were reported although urzua wrote every row.
- **The same rule reports a pin that matches no version of its file** (an error, variant `pin-matches-no-version`): one added or changed since the base must match the file at the head, at the base or at a commit of the branch, whatever its row says. This covers a record new on the branch too. It can report a pin that was right, after a squash or a rebase over a changed file; `urzua fix --rebaseline --apply` clears it. Where the history is cut, the pin is not judged and a warning notice asks for the full history.
- **The editor hook refuses a pin that does not match the file as it is**, and lets the merge base's own pin be put back.
- **`check --base` lists first pins** in the notice `pins-replaced-or-removed`, so a reviewer sees evidence that was added.
- `status.delivery-agreement` no longer says that a file does not exist when its locator only lacks a pin.
