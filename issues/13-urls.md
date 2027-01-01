# #13: URL computation

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md) · **Plan:** §4 URLs, redirects and aliases, §0 URLs and redirects

**Status:** implemented (2026-12-31) in `asguard_core::urls`, with the `url_style`, `page_url` and `[static_urls]` settings (`docs/urls.md`). Pages get their URLs during Indexing, and output collisions are found after it. On the converted site, every Page and Static File outside the posts has Pelican's URL. The exceptions are the sitemap (#26) and 34 icons that are untracked in the site repository. Posts' dated permalinks are #19. Decided while doing this: the migration turns `pages/cv.html` and `pages/enumbers.html` into AsciiDoc Pages with passthrough bodies and Pelican's slugs, because Pelican put them into the theme; and #19 takes a URL's day in the date's own offset.

## Why

Every Page and Static File needs its output URL before validation and rendering.

## Scope

- URL patterns per Collection and for standalone Pages (`/pages/{slug}.html`); `indexify`, `html` and `drop` styles.
- Static Files keep their path, with `EXTRA_PATH_METADATA`-style remaps (for example `extras/robots.txt` to `/robots.txt`) in `site.toml`.
- Two sources producing one URL is an error naming both.

## Done when

- Page and Static File URLs for `refs/content` match Pelican's output (checked properly in #29).
