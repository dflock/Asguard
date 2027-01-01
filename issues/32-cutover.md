# #32: Cutover

**Milestone:** M4 · **Depends on:** [#15](15-validation-check.md), [#22](22-listings.md), [#23](23-feeds.md), [#26](26-sitemap.md), [#28](28-htaccess-block.md), [#29](29-url-baseline-check-previous.md), [#31](31-series-related.md) · **Plan:** §0 Cutover gate

## Why

v1 is done when Asguard publishes the site.

## Scope

- Run the gate: URL equality, zero validation errors, one visual spot check per layout.
- Preview the full output, including `.htaccess`, on the local Apache vhost.
- Merge the migration branch and switch publishing.

## Done when

- The live site is published by Asguard, and Pelican's configuration is retired.
