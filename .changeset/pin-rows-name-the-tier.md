---
default: patch
closes: [BUG-229]
---

The rows `urzua fix --pin` writes (`Pinned`, `--replace` and `--remove`) now name each locator with its tier, such as `code:src/a.rs`, and `diff.pin-changed-unattested` matches the tier. A record that cites the same file as `code:` and `test:` evidence now needs a row for each tier's removal, addition or replacement instead of one row covering both. A row written without a tier, by an older release, still covers every tier.
