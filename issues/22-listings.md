# #22: Declared Listings

**Milestone:** M3 · **Depends on:** [#19](19-blog-collection.md), [#21](21-taxonomies-slugs.md), [S2](spikes/S2-standalone-inline-html.md) · **Plan:** §0 Listings, Feeds and menus

## Why

Nothing appears that `site.toml` doesn't declare.

## Scope

- Listings on a Collection or Taxonomy: URL pattern, layout, optional pagination.
- Pagination with Pelican's `{name}{number}.html` and an orphan threshold.
- Archives by year, month and day; Taxonomy overviews; one Listing per Taxonomy value.
- Layout lookup by most specific name (`tag-til.html`, then `tag.html`, then `taxonomy.html`).
- Listing summaries, per S2 (plan §3 "Page summaries"):
  - the source, in order: `:description:`, `[abstract]`, then the preamble's top-level blocks within `summary-words` (default 140), always up to and including the first paragraph, then the first section's blocks if there's no preamble;
  - an HTML cleaning pass with an HTML rewriter: remove the footnotes `<div>` and `id` attributes, and point `href="#…"` at the Page's URL.
- Titles in Listings are the Page's plain-text title, escaped by the template (S2).
- Decide whether a Tag or Category used only by Drafts gets a Listing page in a published build. The Site Model has every Tag, Drafts included (#21). Pelican's `drafts` plugin wrote an empty page for each of the 62 Tags the worktree's Drafts use alone (`output/tag/andrew-gallant.html` and others, 2026-04-01), and `asguard check --previous` (#29) would report them as gone.

## Done when

- Every published post has a summary; the two that start with a section use the fallback, and `magic-phone-numbers…` shows its first paragraph, not just its figure.
- No Listing page repeats an `id` or has a `#` link to an anchor it doesn't contain.

- The home page, `/blog/`, the archives, `/tags.html`, `/categories.html` and every Tag and Category page exist at Pelican's URLs.
