# #28: Generated block in `.htaccess`

**Milestone:** M4 · **Depends on:** [#27](27-aliases-redirect-rules.md) · **Plan:** §0 URLs and redirects

## Why

`.htaccess` is mostly server configuration, which Asguard shouldn't own.

## Scope

- Treat the site's `.htaccess` as a template and replace one marked block with generated rules.
- Fail clearly if the markers are missing or duplicated.

## Done when

- Rebuilding twice gives a byte-identical `.htaccess`.
