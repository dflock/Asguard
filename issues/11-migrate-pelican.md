# #11: Pelican migration script

**Milestone:** M1 · **Depends on:** none · **Plan:** §0 Content migration

**Status:** implemented (2026-12-31) in `tools/migrate-pelican/` and run on the site's `asguard` branch, in the worktree `~/Projects/duncanlock.net-asguard`, committed there as `d36805d`.

## Why

Content stays portable AsciiDoc, so Pelican-isms are converted once rather than supported forever.

## Scope

- `tools/migrate-pelican/`: a throwaway script run on a branch of the site repository.
- Metadata mapping as in plan §0, including `:revdate:` and the site-default author.
- `link:{filename}…[text]` to `xref:…[text]`; `{static}/…` to root-relative paths; `{slug}` in paths to `{page-slug}`.
- Copy the two includes from outside the repository (`simple-readability.css`, `update-eget.sh`) into `includes/`; fix or remove the two missing playlists. The two in the repository (`opml2adoc.py`, `plugins/extract_asciidoc_toc/`) stay, because the include sandbox is the Site Directory.
- Leave `cv.html` and `enumbers.html` as Static Files.

## Found while doing #7 (2026-12-28)

A check of `refs/content` with the metadata rules applied in memory found more than plan §0 covers:

- **The header ends at the first blank line.** 28 of the 29 posts that already have a `= Title` line have a blank line between it and their attributes, so `:date:`, `:slug:` and `:tags:` are body attributes there. Pelican's reader took them anyway; Asguard and Asciidoctor don't. Remove that blank line.
- **`:meta_description:`** is on 105 Pages, but §0 mapped only `:summary:` (6). Decided: both become `:description:`, the one description key (plan §0 updated).
- **`:created:`** is on 30 Pages, unmapped. Decided: it becomes `:page-draftdate:`, except on gig reviews (below).
- **Gig reviews** (`:template: review`, 6 Pages): `:date:` is the gig date, and `:created:` is when the review was published. Decided:
  - `:created:` becomes `:page-pubdate:`, and `:date:` becomes `:page-gigdate:`. Reviews get no draftdate.
  - The four published reviews (Florence + the Machine, Morcheeba, Nick Cave & Warren Ellis, Sigur Rós) get new dated URLs. Each gets its old URL as a `:page-aliases:` entry, such as `/blog/2022/10/04/review-florence-the-machine-gig/`. They also move in post order and may show again in feed readers; that's accepted.
  - `gigdate` stays text for templates to format; Asguard parses only its three lifecycle dates.
- **Theme keys** get the `page-` prefix so templates see them: `:thumbnail:` (16), `:artist:`, `:venue:`, `:rating:`, `:setlist:` (6–7 each), `:homepage:`, `:github:`, `:extra_css:`, `:schema:`, `:figure_numbers:`. Names stay one word where they are (`gigdate`, not `gig-date`), because hyphenated names are awkward in templates. `:toc:` stays as it is.
- **`:setlist:`** comes as a bare playlist ID, a full URL or a `VL`-prefixed ID, and is empty on two drafts. Open: normalise to full URLs here, or leave it to the template.
- **`site.toml`** for the migrated site (#5): `static = ["images", "extras", "files"]`, `partials = ["includes"]`, `ignore = ["stats", "data", "vectors", "draft-posts", "*.gnumeric"]`. Pelican published none of the ignored ones. `pelicanconf.py` and `publishconf.py` are in `refs/content` but not in the real Content Folder.
- **Two dates** have a `T` before the offset (`2021-06-16 20:43:05T-07:00`), which Asguard rejects. Write every date as `YYYY-MM-DD HH:MM:SS±HH:MM`.

With those applied, all 132 posts get a title, a publication date and a slug; `stats/stats.adoc` (retired) has no title.

## Found while doing #9 (2026-12-28)

`asguard build` on a copy of `refs/content`, with the `site.toml` above, renders all 139 Pages. Its only errors are the four includes in the scope list: the two missing gig playlists (`{slug}-setlist.adoc` on the Gogol Bordello review, `{slug}-playlist.adoc` on Kraftwerk) and the two files outside the repository. 145 of its 148 `missing-attribute` warnings are `{static}`.

- **Pelican's default layouts.** Pelican gives posts the `article` template and Pages in `pages/` the `page` template. Asguard's default is `page` for every Page, so the script adds `content/posts/_attributes.adoc` with `:page-layout: article`. The reviews keep their own `:page-layout: review`, which wins over the folder's.

## Found while doing #10 (2026-12-30)

- **`:toc:` in the body.** 7 Pages set `:toc:` after the header's blank line, where it's a body attribute and acdc warns `header-only-attribute`. Move it into the header (the blank-line fix above does that).
- **`site.toml`** also needs `theme = "themes/blueprint"`, `html_variant = "semantic"`, `highlight-style = "one-dark-pro"` in `[attributes]`, and an `[extra]` table translated from `pelicanconf.py` (`themes/blueprint/ASGUARD.md` lists the keys). `extra.author_email` is optional. The feed links go in `[profiles.publish.extra]`.
- **The theme** moves from this repository's `themes/blueprint/` into the site's `themes/blueprint/`.
- **The icon sprite sheet** is a theme Asset now (`themes/blueprint/static/images/icon_sheet.svg`), so `content/images/icons/icon_sheet.svg` and Pelican's build step for it can go, once nothing else links to it.

## Done (2026-12-31)

- **Run** on the site's `asguard` branch, made from `master` at `0189159`. It converted 136 Pages and 32 Partials. `asguard build` writes all 136 Pages with no errors. The only warnings are 17 heading levels, the 5 known unresolved references and 3 missing attributes: `{fn-subl}`, plus `{num_threads}` (a code span in a Partial) and `{content-goes-here}`. Those last two are literal braces in the text, not Pelican syntax, and Pelican showed them the same way.
- **Output Folder** is `output-asguard/`, so Asguard and Pelican can both build the branch until the cutover. The site's `.gitignore` already covers it (`output**`).
- **`:category:`** is dropped only when it's the name of the Page's own folder. The 24 `til/` and `thanks/` posts set `tech` or `home & garden`, which isn't their folder, so they keep it as `:page-category:`. That's right whichever folder rule #21 uses.
- **`{filename}` links** become xrefs relative to the Page, Asciidoctor's rule. The one in a Partial (`micro.adoc`) is relative to the Page that includes it.
- **`{static}`** is rewritten only in image and link targets (151). A `{static}` link to an `.adoc` file is a link to that Page, so it becomes an xref, like `{filename}`. Pelican made it a link to the Page's HTML. There are two: the blogroll post's link to the Blogroll page, and a link to the Better Figures post in `how-i-upgraded-this-website-to-pelican-33.adoc`. That second one had no `link:`, so it has always shown as raw text on the live site. The other mentions are prose about Pelican, so they're escaped to stay text. The ones in code blocks are left alone.
- **The missing playlists** are on two draft reviews with empty `:setlist:`. Their includes get `opts=optional`, so they work once the playlist file exists.
- **The outside includes** are snapshots in `content/includes/posts/…/`. `site.toml` ignores `includes/**/*.css` and `includes/**/*.sh`, because files in a Partial folder that aren't AsciiDoc would otherwise be published.
- **`draft-posts`** isn't ignored: it's an empty folder, which git doesn't keep.
- **`:setlist:`** values are left as they are, in their three forms; the template can handle them.
- **Left for the author:**
  - Three posts in the main working tree aren't committed, so they aren't on the branch: `state-of-asciidoc-ecosystem.adoc` and two TILs. Convert them with `--only` once they're there.
  - `norse-mythology-by-neil-gaiman.adoc` sets `:author: Neil Gaiman`, so it's credited to him, as it was in Pelican.
  - The stray `{static}/pages/blogroll-links.adoc` paragraph in `automatically-publishing-a-blogroll-from-an-opml-file.adoc` was a mistake; the author removed it on `master` (uncommitted), and it's removed on the branch too.
  - The site's helper scripts (`new-post.sh`, `new-til.sh`, `new-gig.sh` and others) still write Pelican metadata.
  - `content/images/icons/icon_sheet.svg` is still there.

## Done when

- After the script, no Pelican metadata keys or `{filename}`/`{static}` references remain.
- The readiness counts drop to the heading-level warnings, the 5 known unresolved references and `{fn-subl}`.
