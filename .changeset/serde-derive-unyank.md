---
default: patch
closes: []
---
Update `serde` and `serde_derive` from 1.0.229, which was yanked, to 1.0.230 in `Cargo.lock`, so `cargo install --locked urzua` no longer resolves a yanked crate and `cargo deny` passes.
