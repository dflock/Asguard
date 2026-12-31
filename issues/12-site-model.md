# #12: Owned Site Model and Indexing

**Milestone:** M2 · **Depends on:** [#7](07-header-metadata.md), [#5](05-discovery.md) · **Plan:** §3 Build pipeline, ADR 0001

**Status:** implemented (2026-12-31) in `asguard_core::site`. `asguard build` now parses and indexes every Page in parallel, then renders from the kept Documents, and returns the Site Model in its `Report`. The Site Model takes about 23 ms for `refs/content` (172 Pages) and about 30 ms for the converted site, measured with `cargo run --release -p asguard-render --example site_model -- SITE_DIR`.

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
