# #13: URL computation

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md) · **Plan:** §4 URLs, redirects and aliases, §0 URLs and redirects

## Why

Every Page and Static File needs its output URL before validation and rendering.

## Scope

- URL patterns per Collection and for standalone Pages (`/pages/{slug}.html`); `indexify`, `html` and `drop` styles.
- Static Files keep their path, with `EXTRA_PATH_METADATA`-style remaps (for example `extras/robots.txt` to `/robots.txt`) in `site.toml`.
- Two sources producing one URL is an error naming both.

## Done when

- Page and Static File URLs for `refs/content` match Pelican's output (checked properly in #29).
