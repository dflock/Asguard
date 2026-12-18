# #15: Validation and `asguard check`

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md), [#13](13-urls.md), [#6](06-diagnostics.md) · **Plan:** §4 The build as a validator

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
