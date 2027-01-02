# #21: Pelican-compatible slugs, Categories and Tags

**Milestone:** M3 · **Depends on:** [#19](19-blog-collection.md), [S3](spikes/S3-pelican-slugs.md) · **Plan:** §0 URLs and redirects, GLOSSARY

**Status:** implemented (2027-01-01). Tags and Categories are two built-in Taxonomies (`asguard_core::taxonomy`, `docs/page-metadata.md` "Tags and Categories").
- **Slugs:** `slug::slugify` after decoding character references. A unit test pins the site's 172 Tag and Category strings, Drafts included, plus S3's `posts`, to Pelican's slugs from `spike/pelican-slugify/expected.tsv`. There are 172 rather than S3's 169 because posts have gained Tags since. The 4 strings that list doesn't have (`technology`, `google`, `microsoft`, `chromeos`) are their own slugs.
- **Tags** split on `;` if there is one, or else on `,`. Keywords split only on `,`.
- **Categories:** `:page-category:`, or else the first folder below the Collection's folder. Pages outside a Collection have none (`category-outside-collection`), and the 6 Drafts directly in `posts/` have none.
- **Names:** a value's display name is its most common spelling over every Page, and other spellings get `taxonomy-spelling` at their entry. It's a warning, and an error with `--strict` (decided after review), so a published build can't show one Tag two ways. A value with no slug gets `empty-slug`.
- **Where it goes:**
  - The Site Model has `tags` and `categories` (slug → name and Pages).
  - Templates get `page.tags` (display names), `page.tag_slugs`, `page.category` and `page.category_slug`.
  - `asguard index --json` gains `tag_slugs`, `category` and `category_slug`.

Checked on the worktree, with Pelican's `output/` of 2026-04-01:
- **Categories:** the 4 Categories of published posts (`home-garden`, `personal`, `politics`, `tech`) are exactly Pelican's, with the same names.
- **Tags:**
  - The 103 Tags of published posts all have a Pelican Tag page, with the same name.
  - Pelican has 63 more. 62 are Tags used only by Drafts, which Pelican's `drafts` plugin gave empty pages. The last, `firefox`, comes from the untracked Firefox post (#19).
  - Whether Draft-only Tags get Listings is now a question for #22.
- **Warnings:** no value on the site has two spellings, so there are no `taxonomy-spelling` warnings.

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
