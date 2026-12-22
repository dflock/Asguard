# #18: Word Count and reading time

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md), [S4](spikes/S4-word-count.md) · **Plan:** GLOSSARY Word Count, §0 Page data

## Why

One honest number for both statistics and reading time.

## Scope

- Implement the counting rule from S4 (`spike/RESULTS.md` §18) during Indexing:
  - walk `DocumentRef::descendants()`, reading titles, captions, paragraphs, list items and terms, verse content, quote attribution and citation, and footnote definitions;
  - walk inlines, skipping footnote and callout markers, anchors, inline images and icons, concealed index terms, inline STEM and raw passthroughs, and use `InlineTextTransform` for the rest;
  - count whitespace tokens that contain a letter or digit.
- Reading time from Word Count at a configurable rate.
- Expose both in the Site Model and templates.

## Done when

- Counts for the S4 sample posts match the spike's figures.
