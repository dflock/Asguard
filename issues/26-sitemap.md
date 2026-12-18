# #26: Sitemap

**Milestone:** M3 · **Depends on:** [#13](13-urls.md), [#2](02-site-config-and-profiles.md) · **Plan:** §0 Listings, Feeds and menus

## Why

Crawlers need it, and `check --previous` reads the live one.

## Scope

- URLs with `lastmod` from `revdate`, falling back to the publication date; no `priority` or `changefreq`.
- Only with an absolute site URL.

## Done when

- The sitemap lists every published URL, and no Draft or Unlisted Page.
