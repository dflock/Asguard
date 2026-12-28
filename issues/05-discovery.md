# #5: Discovery of Pages, Partials, Site Files and Static Files

**Milestone:** M1 · **Depends on:** [#2](02-site-config-and-profiles.md) · **Plan:** §3 Build pipeline step 1, GLOSSARY

## Why

Every later stage needs to know what kind of file it's looking at.

## Scope

- Walk the Content Folder (`content` in `site.toml`, default `content`, already in `SiteConfig::content`) and classify each file as a Page, Partial (`_` prefix or `partials/`), Site File (`nav.adoc`, `_attributes.adoc`) or Static File (configured static folders, and non-AsciiDoc files such as `pages/cv.html`).
- Ignore rules from `site.toml`.
- Stable ordering, so output doesn't depend on file system order.

## Done when

- `refs/content` classifies with no surprises: about 140 Pages, `cv.html` and `enumbers.html` as Static Files, the `images`, `extras` and `files` folders as Static Files.
