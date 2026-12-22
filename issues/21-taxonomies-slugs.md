# #21: Pelican-compatible slugs, Categories and Tags

**Milestone:** M3 · **Depends on:** [#19](19-blog-collection.md), [S3](spikes/S3-pelican-slugs.md) · **Plan:** §0 URLs and redirects, GLOSSARY

## Why

Tag and Category URLs must not change.

## Scope

- Slug function, per S3: decode character references in the value, then `slug::slugify`. Don't hand-roll Pelican's rules. The crate gives Pelican's slug for every existing value, and for new values its output is preferred (`Node.js` → `node-js`, `snake_case` → `snake-case`).
- A unit test pinning the site's 169 Tag and Category strings to their current slugs.
- Tags split on `;` if the value has one, otherwise on `,`, as Pelican does.
- Category: one value per Page, from the folder under `posts/` or `:page-category:`. Every nested post sets `:category:` today, so this matches Pelican's immediate-folder rule. Decide before publishing the 6 Drafts directly in `posts/`: Pelican would give them the Category `posts`.
- Tags: from `:page-tags:` or `:keywords:`; a Taxonomy value is identified by its slug; its display name is the most common spelling; differing spellings give a warning.

## Done when

- Every existing Tag and Category URL matches Pelican's.
