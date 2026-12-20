# U1: Offer to write the xref resolver

**Type:** upstream conversation (no Asguard code) · **When:** Before the docs-site phase

**Status:** done upstream. The maintainer shipped the resolver as #649 on 2026-12-19. Asguard uses it in #14. One possible follow-up: a resolver hook for targets inside the document's own catalog, for links between book chunks (plan §4). Raise it when chunking starts.

## Why

The maintainer promised a conversion-time resolver on #504. v1 doesn't need it, because every converted link has explicit text, but the docs features do (empty link text, `<<id>>` to a shared page, links between book chunks). Asguard prototyped one in October.

## Steps

- Comment on the maintainer's tracker offering a PR, linking `upstream-issues/10-html-conversion-time-xref-resolver.md` as the design.
- If accepted, implement it upstream, matching acdc's style and tests.
- If it stalls, fall back to the `postprocess` module described in plan §5.
