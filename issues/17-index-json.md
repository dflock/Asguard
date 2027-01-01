# #17: `asguard index --json`

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md) · **Plan:** §0 Page data

**Status:** implemented (2027-01-01), without Word Count. `asguard index` runs Indexing only, with no checks, rendering or writing. It prints one tab-separated line per Page, and `--json` writes a curated, versioned view of the Site Model (`docs/index-json.md`). Every Page is included, Drafts too, with `published` saying whether this build publishes it. Author emails and Static Files are left out. The JSON is written even when Indexing reports problems; the exit status follows `failure_level`. Decided while doing this: Word Count comes with #18, which also rewrites the plot scripts, so this issue's Done-when moved there; there's no single `date` field, so scripts use `pubdate`, or else `draftdate`; adding a field keeps `schema`, and anything else bumps it.

## Why

External scripts (the stats plots) need a supported input instead of grepping AsciiDoc.

## Scope

- Write the Site Model as JSON: Pages with URL, title, dates, Draft flag, Unlisted flag, Taxonomy values and Word Count.
- Document the schema and version it.

## Done when

- ~~The plot scripts in `refs/content/stats` can be rewritten to read it.~~ Moved to [#18](18-word-count.md), since the scripts need Word Count.
