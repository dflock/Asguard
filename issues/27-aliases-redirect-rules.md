# #27: Aliases and Redirect Rules

**Milestone:** M4 · **Depends on:** [#13](13-urls.md) · **Plan:** §0 URLs and redirects, GLOSSARY

## Why

The 42 hand-written rules in `.htaccess` come under the validator.

## Scope

- `:page-aliases:` for old source paths and URLs.
- Redirect Rules in `site.toml`: 301, 302 or 410; exact or prefix match.
- Targets validated; chains flattened to one hop with a warning; loops are errors.

## Done when

- The existing compose-key chain flattens, and the `/modx/` 410 survives.
