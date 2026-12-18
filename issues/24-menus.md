# #24: Menus

**Milestone:** M3 · **Depends on:** [#13](13-urls.md) · **Plan:** §0 Listings, Feeds and menus

## Why

Pelican's four link lists become validated menus.

## Scope

- Named menus in `site.toml`: `label`, optional `icon`, `target` as a source path or external URL.
- Source-path targets validated and turned into URLs.

## Done when

- A menu item pointing at a missing Page is an error at the `site.toml` line.
