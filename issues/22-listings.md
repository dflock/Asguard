# #22: Declared Listings

**Milestone:** M3 · **Depends on:** [#19](19-blog-collection.md), [#21](21-taxonomies-slugs.md), [S2](spikes/S2-standalone-inline-html.md) · **Plan:** §0 Listings, Feeds and menus

## Why

Nothing appears that `site.toml` doesn't declare.

## Scope

- Listings on a Collection or Taxonomy: URL pattern, layout, optional pagination.
- Pagination with Pelican's `{name}{number}.html` and an orphan threshold.
- Archives by year, month and day; Taxonomy overviews; one Listing per Taxonomy value.
- Layout lookup by most specific name (`tag-til.html`, then `tag.html`, then `taxonomy.html`).
- Listing summaries per S2's decision.

## Done when

- The home page, `/blog/`, the archives, `/tags.html`, `/categories.html` and every Tag and Category page exist at Pelican's URLs.
