# #21: Pelican-compatible slugs, Categories and Tags

**Milestone:** M3 · **Depends on:** [#19](19-blog-collection.md), [S3](spikes/S3-pelican-slugs.md) · **Plan:** §0 URLs and redirects, GLOSSARY

## Why

Tag and Category URLs must not change.

## Scope

- Slug function per S3's decision.
- Category: one value per Page, from the subfolder or `:page-category:`.
- Tags: from `:page-tags:` or `:keywords:`; a Taxonomy value is identified by its slug; its display name is the most common spelling; differing spellings give a warning.

## Done when

- Every Tag and Category URL matches Pelican's.
