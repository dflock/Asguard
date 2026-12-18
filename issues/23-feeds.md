# #23: Feeds

**Milestone:** M3 · **Depends on:** [#22](22-listings.md) · **Plan:** §0 Listings, Feeds and menus

## Why

Feed readers don't follow redirects reliably, so the paths must not change.

## Scope

- A Feed belongs to a Listing; Atom and RSS; full content with absolute URLs.
- `feeds/all.{atom,rss}.xml` and `feeds/{slug}.{atom,rss}.xml` per Category.
- Only in Profiles that turn Feeds on.

## Done when

- Both feeds validate (W3C validator) and contain the same entries as Pelican's.
