# #14: Reference normalizer for xref URLs

**Milestone:** M2 · **Depends on:** [#13](13-urls.md) · **Plan:** §4 Cross-page xrefs

## Why

Relative xrefs, including those inside includes, must become the target's real URL.

## Scope

- A reference normalizer that resolves targets against the xref's source file and the Site Model, and applies Aliases once #27 exists.
- `relfileprefix` and `relfilesuffix` set to match the URL style.
- Explicit link text required in v1; empty text stays acdc's default until the resolver (U1).

## Done when

- `xref:../tech/foo.adoc[text]` from inside a Partial in another folder links to `/blog/…/foo/`.
