# #17: `asguard index --json`

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md) · **Plan:** §0 Page data

## Why

External scripts (the stats plots) need a supported input instead of grepping AsciiDoc.

## Scope

- Write the Site Model as JSON: Pages with URL, title, dates, Draft flag, Unlisted flag, Taxonomy values and Word Count.
- Document the schema and version it.

## Done when

- The plot scripts in `refs/content/stats` can be rewritten to read it.
