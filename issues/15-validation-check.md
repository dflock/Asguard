# #15: Validation and `asguard check`

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md), [#13](13-urls.md), [#6](06-diagnostics.md) · **Plan:** §4 The build as a validator

**Status:** implemented (2027-01-01) in `asguard_core::validate`, run by every build after URLs are claimed, and `asguard check`, which writes nothing (`docs/diagnostics.md`, "Checks and `asguard check`"). Each check has a failing fixture in `crates/render/tests/checks.rs`. On the converted site, `asguard check` reports 16 errors and 20 warnings, all known:

- 7 `broken-link`: `/` and `/blog` on the 403, 404 and 410 Pages, and `/tags.html` in one post. They're Listings (#22).
- 3 `broken-link`: dated `/blog/…/` links on the stats Page. They're post permalinks (#19).
- 5 `broken-xref`: content left over from the Pelican conversion, which acdc warned about as `unresolved-reference` before: `images` and `1` (reStructuredText footnotes), and three links to the Pelican theme's `_article_comments_section`.
- 1 `draft-link`: `posts/tech/three-editor-use-cases.adoc` links to the Draft `posts/tech/thanks/thanks-zachary-yedidia-zyedidia.adoc`.
- 17 `section-level-out-of-sequence` and 3 `missing-attribute` warnings, as before.

Decided while doing this: images and local links are checked where the browser fetches them, against the Page's URL and the Page's `imagesdir`; acdc's `unresolved-reference` gives way to the xref check; a link to an unpublished Draft is an error only from a published Page; acdc reads `opts=inline` SVGs from the Page's folder, and a root-relative one is an error; image `link=` targets are checked as links; `asguard check` renders into layouts but writes nothing.

## Why

This is the plan's most distinctive feature, and the cutover gate requires zero errors.

## Scope

- Xrefs to Pages, sections, discrete headings, blocks and anchors.
- Image targets and local `link:` targets against Static Files; `opts=inline` targets outside the site root.
- Includes: missing, refused, over limits.
- Links from published Pages to Drafts.
- `asguard check`: every check, no output written.

## Done when

- Each check has a failing fixture with the expected diagnostic.
- `asguard check` on the migrated site reports only known issues.
