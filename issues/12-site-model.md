# #12: Owned Site Model and Indexing

**Milestone:** M2 · **Depends on:** [#7](07-header-metadata.md), [#5](05-discovery.md) · **Plan:** §3 Build pipeline, ADR 0001

## Why

Indexing before rendering lets every Page know every other Page's titles, anchors and attributes.

## Scope

- Owned Site Model types: Pages (metadata, anchors including discrete headings, references, includes, images, TOC entries, summaries), Static Files.
- Indexing in parallel from the parse results; Drafts are indexed and marked.
- Keep `asguard build`'s rule, added during #11: a Draft is rendered (its diagnostics count) but written only with `publish_drafts`.
- No references into Documents (ADR 0001).

## Done when

- The Site Model for `refs/content` builds in well under a second.
- Dropping a Document after Indexing loses nothing listings or validation need.
