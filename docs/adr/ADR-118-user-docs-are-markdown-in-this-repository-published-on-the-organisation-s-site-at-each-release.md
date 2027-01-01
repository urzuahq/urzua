---
Stable-Id: 01MB7GX48NHH8ZRDNRFM7NPNRC
Status: Proposed
Date: 2027-01-01
Author: urzua domain agent, drafted for beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 118 — User docs are Markdown in this repository, published on the organisation's site at each release

## Context

`MILE-70` asks that the format and hosting of the user documentation be decided in an ADR. The pages exist as Markdown
under `docs/reference/`. The organisation's site has decided how it publishes the docs of every urzuahq tool, in its own
ADR-1, accepted on 2026-12-02:
https://github.com/urzuahq/urzuahq.github.io/blob/main/records/adr/ADR-1-docs-for-the-org-s-tools-on-this-site-markdown-in-each-tool-s-repo-generated-to-committed-html-at-release-tags.md

urzua cannot check a citation into another repository, so `MILE-70` has no record here to cite. The maintainer was asked
how to settle that and answered on 2026-11-29: "(a) small urzua ADR" (decision 246), described there as "user docs are
the org site's, decided in <site ADR link>".

The site's ADR-1 rejected two other formats: HTML pages written by hand, which drift from the tools and copy text that
already exists here; and building the pages at deploy, which would leave the site's gate checking the source and not the
page that is served. The maintainer chose "markdown in tool repos" on 2026-11-29 (decision 235).

## Options considered

Ways to record that choice here:

| Option | Pros | Cons |
|---|---|---|
| A. A short ADR here that follows the site's (proposed) | `MILE-70` cites a record `urzua check` can resolve; the site's decision is made once | A second record to amend if the site's decision changes |
| B. Waive the item in `MILE-70` and quote the site's ADR | No new record | The item is then waived, though it was done |
| C. Leave the item open until urzua can check a citation into another repository | The link would be checked | Waits on work that is not planned for this release |

## Decision

In the context of urzua's user documentation, facing a milestone that needs its format and hosting decided, we decided
that:

- the pages are written as Markdown in this repository, under `docs/reference/`. That a feature's page lands in the
  change that ships the feature is `MILE-70`'s own item, not part of decision 246
- the organisation's site publishes them at https://urzuahq.github.io/docs/urzua/, generated from a release tag, as the
  site's ADR-1 decides. urzua builds and hosts no site of its own
- on GitHub the same Markdown is readable for `main`, which can be ahead of the release

to achieve docs that are written once, next to the code, accepting that the site shows a change only after a release and
after the site has taken that release.

## Reversibility

Easy. The Markdown stays here whatever publishes it.

## Consequences

- `MILE-70`'s item on format and hosting can cite this record.
- The site can be a release behind. Taking a release is a separate change on the site, and urzua's release does not wait
  for it.
- A page that is new in `docs/reference/` appears on the site only when the site's list of pages names it.

## References

- `MILE-70`
- The site's ADR-1, linked above.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2027-01-01 | Initial record, `Status: Proposed`. **Why:** the maintainer chose a small urzua ADR for `MILE-70` on 2026-11-29 (decision 246); accepting this text is the maintainer's act. | **structural** |
