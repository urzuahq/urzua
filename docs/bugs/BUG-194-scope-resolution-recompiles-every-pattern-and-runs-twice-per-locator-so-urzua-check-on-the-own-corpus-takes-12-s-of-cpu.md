---
Stable-Id: 01M6Z31G358JHNG5Q0SZY2PY4M
Status: Fixed
Found-in: 'a full-release code review, round 5: urzua check on this repository took 45 s (debug) and 12 s of CPU (release)'
Realized-by: code:rust/crates/urzua-core/src/locator.rs@sha256:78fa6ed1a42ab796d7efc6018a2fd74366c16793bc85c352c7d30de0ad63cc53, test:rust/crates/urzua-core/src/locator/tests.rs@sha256:95d816b8f414ece519953aea18f2128faafeb0933606b325f43f911892ec63df
---
# 194 — Scope resolution recompiles every pattern and runs twice per locator, so urzua check on the own corpus takes 12 s of CPU

## What was wrong

Every scope resolution built its regexes from scratch: `compile` built a new `Regex` from the resolver template on each resolution, `select_resolver` rebuilt the anchored glob regex of every resolver on every call, and the `leading` pattern was compiled per call. The same symbol scope in the same file was also resolved twice per locator in one run, once by `embodiment.locator-exists` (`locator_scope_defect`) and once by the drift judge (`pins::read_pin`), each scanning every line of the file, and `read_pin` cloned the whole file text first. On this repository's own corpus `urzua check` cost about 45 s in a debug build and 12 s of CPU in a release build, and every integration test that checks the own corpus inherited it. The cost grows with the number of scoped locators times the number of resolvers, so an adopter with many scoped pins pays it first.

## Why nothing caught it

Every test resolves a handful of scopes against a one-resolver configuration, where building a regex per call is invisible. Nothing measured a whole-corpus run, and the two callers each looked correct on its own: neither could see that the other had already resolved the same scope.

## References

Fixed in `rust/crates/urzua-core/src/locator.rs`: compiled patterns and glob regexes are kept per distinct pattern text, and a finished symbol resolution is kept under its whole key (text, resolver, scope), compared in full on a hit, so two configs or two file texts never share an entry. `pins::read_pin` no longer clones the file text. Output is unchanged: `check`, `check --base`, `audit`, `fix --rebaseline`, `reverify` and `explain --rule` print byte-identical JSON before and after. The tests in `rust/crates/urzua-core/src/locator/tests.rs` under "shared work between resolutions" hold the keying: a repeated resolution, two resolvers with one name, two texts and a failing `leading` pattern each give the answer they gave before. Timings are in the pull request.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-09 | Filed and fixed in one pass. **Why:** the round-5 code review measured `urzua check` on this repository at 12 s of CPU in release, almost all of it scope resolution; the fix changes no output. | **substantive** |
> | 2026-11-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-28 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: code:rust/crates/urzua-core/src/locator.rs@sha256:78fa6ed1a42a, test:rust/crates/urzua-core/src/locator/tests.rs@sha256:95d816b8f414 Reason: locator.rs keeps each compiled pattern and glob regex per pattern text and each finished symbol resolution under text digest, resolver and scope, so neither is built or scanned twice; later changes added kind suffixes, evidence categories and a persisted index and kept that. The five shared-work tests in locator/tests.rs hold the keying and pass **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
