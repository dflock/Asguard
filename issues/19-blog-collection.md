# #19: Blog Collection and permalinks

**Milestone:** M3 · **Depends on:** [#13](13-urls.md) · **Plan:** §4 Collections and permalinks

**Status:** implemented (2027-01-01). `[collections.<name>]` has `folder`, `permalink` and `sort` (`asguard_core::collections`, `docs/site-toml.md` "Collections", `docs/urls.md` "Collections"). Every Page under the folder, at any depth, is in the Collection. Folders can't overlap, a Profile can't set Collections, and `feed` and `archives` are unknown keys until #23 and #22. A Page's date is `:page-pubdate:`, or a date prefix on its file name (which then isn't in the default slug), or for a Draft `:page-draftdate:`. The URL takes the date as written, in its own offset. A dated permalink with no date is an `undated-page` error. `page.collection` is in the Site Model, templates and `asguard index --json`, and the Site Model keeps each Collection's Pages newest first (`SiteModel::collection`).

On the worktree, with `[collections.blog]` in `site.toml`, all 129 posts are in the blog and 64 are published. Against Pelican's `output/` of 2026-04-01:

- 60 post URLs are the same. Two of them, written with `+00:00`, are the 25th and 4th as written but the 24th and 3rd in `America/Vancouver`.
- 4 reviews differ by design: their date is now their publication date, not the gig date, and each has Pelican's URL in `:page-aliases:` (#27).
- 1 post Pelican has, `how-to-agressively-unload-or-hibernate-tab-in-firefox`, is untracked in the site repository, so the worktree doesn't have it. Its `+01:00` date would give Pelican's URL.

Of the 22 file xrefs, 19 render with Pelican's URL, and 1 is to a Page (#13). 1 is to the Sigur Rós review, which has its new URL and the old one as an alias. 1 is to `thanks-zachary-yedidia-zyedidia`, which is now a Draft, so it's a `draft-link` error (#15); Pelican's current output drops that link too. `published_output/` of 2024-06-16 also has the three `thanks-*` posts that are Drafts now.

`tools/diagrams/url_styles.py` was run again, and the diagrams didn't change: its toy site has no Collection.

## Why

Posts keep `/blog/{year}/{month}/{day}/{slug}/`.

## Scope

- `[collections.<name>]` with path, permalink pattern and sort order.
- Placeholders `{slug}`, `{year}`, `{month}`, `{day}`, `{collection}`, `{<page attribute>}`.
- Publication date from `:page-pubdate:` or a date prefix in the file name; missing or unparseable dates are errors.
- The URL's day is taken in the offset the date is written with, as Pelican did: `2024-01-04 00:32:59+00:00` is the 4th, not the 3rd in `America/Vancouver`. A date without an offset is in the site timezone. (Decided in #13: it keeps two of the author's URLs.) `meta::parse_date` converts to the site timezone and loses the written offset, so the date as written must be kept.

## Done when

- Every post URL matches Pelican's.
- Every xref to a post renders with Pelican's URL (the 22 file xrefs on the converted site, #14).
