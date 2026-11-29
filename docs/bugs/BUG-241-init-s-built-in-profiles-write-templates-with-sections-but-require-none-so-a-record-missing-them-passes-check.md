---
Stable-Id: 01M8JHWDCWPCQ9GZGKKG4GKMBH
Status: Open
Found-in: "urzua 0.4.16, `urzua init --types adr,rfc,spec,prd --dir docs` in an empty repository, on 2026-11-29 while answering the org site repository's adoption questions"
Realized-by:
---
# 241 — init's built-in profiles write templates with sections but require none, so a record missing them passes check

## What was wrong

`urzua init --types` writes each built-in profile with a starter template that has sections. The adr, rfc and prd templates have four `##` sections each (adr: Context, Options considered, Decision, Consequences), and the spec template has one. The profile itself declares no sections: `required_sections` is empty for every greenfield type (`rust/crates/urzua-cli/src/commands/init_greenfield.rs`), and `section.required` is not among the rules the generated configuration enables. An ADR whose body is only its title therefore passes `urzua check` with no section finding. Reproduced on 2026-11-29: the only findings on such a record were `field.quality` (blank `Deciders`) and `filename.title-consistency`.

An adopter reads the template as the record's shape, but the configuration does not hold any record to it. That is a gap in the config-driven claim: the shape exists in the template and nowhere the engine checks.

## Why nothing caught it

The greenfield tests check that each profile and its template are written and that a new record passes check. None writes a record missing its template's sections and expects a finding. Adoption mode (`init` over existing records) does propose `sections.required` for a headerless corpus, so the two modes disagree on whether sections are part of a type.

## Open question

Which sections each profile requires (all of its template's sections, or a named subset such as an ADR's Decision), and at which level `section.required` is written, is a design call for whoever fixes this, not settled here.

## References

The site adoption plan and the setup-prompt review relayed through the org orchestrator on 2026-11-29, which asked that any engine bug found there be filed.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-29 | Filed as Open. | **structural** |
