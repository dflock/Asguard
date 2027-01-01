# #31: Series in the theme, and Related Pages

**Milestone:** M3 · **Depends on:** [#19](19-blog-collection.md), [#21](21-taxonomies-slugs.md), [#25](25-template-data.md) · **Plan:** §0 Page data, GLOSSARY

Was #20. Moved after #25 on 2027-01-01, once Series became theme work that needs `site.pages`.

## Why

Six posts form Series, and related posts appear after each post today. Pelican's `series` and `related_posts` plugins did this. `RELATED_POSTS_MAX` was 4.

## Decided (2027-01-01)

**Series are drawn by the theme, not computed by Asguard.** `:page-series:` stays a plain Page attribute, which templates already see as `page.attributes.series`. blueprint finds a post's parts in `site.pages` (#25) with MiniJinja's filters, as the `stats` layout does its numbers. Asguard has no Series code. This is the approach chosen for the stats: Asguard exposes general Page data, and the theme decides what to draw. It keeps the Series in the sidebar and after the post, and needs no content changes.

Alternatives we considered:

- Asguard computes `page.series`. Rejected, because Series are presentation, and general Page data lets a theme draw them.
- A Partial of xrefs per Series, which each part includes. It works today: acdc sets `{docname}` to the including Page's name, so `ifeval::["{docname}" == "part-1"]` can bold the current part, an xref with no text gets the part's title, and `ifdef::draft[]` hides a Draft part. Rejected, because the list could only be in the post body, not the sidebar, and it needs hand upkeep and content changes.

The rule the theme implements, as Pelican's plugin did:

- A Series is the Pages in `site.pages` with the same `series` attribute, in any Collection or none. Unlisted Pages are left out. Drafts are in it only when they're published (`--profile draft`), so part 2 of "How I built this website, using Pelican", a Draft, is left out of published builds, as Pelican left it out.
- A Page always sees its own Series, with itself in it, even when it's Unlisted or a Draft preview.
- Parts with `:page-series-order:` come first, by that number. The rest follow by pubdate (else draftdate), oldest first, then by path.
- The theme shows the position (from 1), the total, the parts, and previous and next.
- The theme's Series are checked on a Site Model the size of the perf corpus. If looping over `site.pages` for every post is too slow there, a generic filter, not a Series feature, comes back to this issue.

**Related Pages are computed by Asguard**, as agreed for #20:

- The candidates are the other published Pages in the same Collection. Unlisted Pages and Drafts are never included, even in a draft build. Pages outside a Collection have none.
- A candidate shares at least one Tag. The score is the number of shared Tags, compared by Tag slug (#21). Ties go to the newer pubdate, then the path.
- Parts of the same Series aren't left out, as with Pelican. blueprint shows the Series instead when a post is in one.
- `related = 4` in a `[collections.<name>]` table sets the count, with 5 as the default, as in Pelican. `0` turns them off. The worktree's `site.toml` sets 4.
- It's worked out once, after Indexing and URL claims. The Site Model keeps each Page's Related Pages as sources, and templates get `page.related`. Each item has the same fields as an item of `site.pages` (#25), so nothing nests.
- `asguard index --json` doesn't change.

## Scope

- Related Pages as above, in the Site Model and `page.related`, with `related` in `[collections.<name>]`.
- blueprint's `article-sidebar-series.html.jinja` and `related-posts.html.jinja` compute the Series from `site.pages` and use `page.related`, in both copies of the theme (this repository's `themes/blueprint` and the worktree's).
- Docs: the Series recipe for themes in `docs/layouts.md`, and `related` in `docs/site-toml.md`.

## Done when

- The existing Series show in the right order with no content changes: "Speedrunning Computer Games History" as parts 1 to 4, and "How I built this website, using Pelican" as part 1 of 1 in a published build and 1 of 2 with `--profile draft`.
- Every published post's Related Pages are compared with Pelican's `output/`. The top scores match. Where tied posts differ, that's noted, because Pelican's order for ties is arbitrary: its plugin iterates over a Python `set`.
