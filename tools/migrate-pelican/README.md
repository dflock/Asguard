# migrate-pelican

Converts duncanlock.net from Pelican to Asguard, in place (issue #11, plan v5 §0). It's a throwaway script for one site, so it has the site's settings and paths built in. Python 3 standard library only.

```sh
# Once, on the site's `asguard` branch:
python3 -I tools/migrate-pelican/migrate.py ~/Projects/duncanlock.net-asguard --theme themes/blueprint

# Later, for Pages written in Pelican's format since:
python3 -I tools/migrate-pelican/migrate.py ~/Projects/duncanlock.net-asguard --only content/posts/tech/new.adoc
```

It refuses to run a second time on a site with a `site.toml`, apart from `--only`. To try it again, reset the branch first (`git checkout -- . && git clean -fd`).

## What it does

- **Headers:** a `= Title` line, then the metadata with no blank lines, so `:toc:` and the rest are header attributes. Footnote definitions (`:fn-*:`) stay where they were, in the body.
- **Metadata**, as plan §0 maps it:
  - Most keys get new names: `:date:` becomes `:page-pubdate:`, `:modified:` becomes `:revdate:`, `:summary:` and `:meta_description:` become `:description:`, and so on.
  - Gig reviews are different: their `:date:` is the gig date, so it becomes `:page-gigdate:`, and their `:created:` becomes `:page-pubdate:`. The published reviews get their old URL as `:page-aliases:`.
  - `:category:` is dropped when it's the name of the Page's folder, and becomes `:page-category:` otherwise. The `til/` and `thanks/` posts keep theirs.
- **Dates** are written as `YYYY-MM-DD HH:MM:SS±HH:MM`. A date without an offset gets the America/Vancouver offset for that day.
- **Body:**
  - `link:++{filename}…++[…]` becomes `xref:` with a path relative to the file it's in. In a Partial, that's the Partial's own folder, because Asguard resolves an xref from the file it's written in.
  - `{static}/…` in image and link targets becomes `/…`, and `{slug}` becomes `{page-slug}`. Both targets are checked to exist.
  - A `{static}` link to an `.adoc` file links to that Page, so it becomes an `xref:` too.
  - Other `{static}` and `{filename}` text outside verbatim blocks is prose about Pelican, so it's escaped (`\{static}`) to keep it as text.
  - A reference to an attribute that nothing defines is meant literally, as in `make -j {num_threads}`, so it's escaped too (`\{num_threads}`). Pelican showed it as written. "Defines" means any attribute entry in the content, the entries the script writes, `site.toml`'s attributes, or one of Asciidoctor's built-in attributes. A reference to an attribute defined later in the same file, such as `{fn-subl}`, isn't escaped: Asguard reports it as `missing-attribute`, because it's a real mistake.
  - Listing, literal, passthrough and comment blocks are left alone.
- **Includes:**
  - The two that read outside the repository are copied into `content/includes/` as snapshots, and `site.toml` ignores those copies so they aren't published.
  - Includes of playlists that don't exist yet (on two draft reviews) get `opts=optional`.
- **Raw HTML Pages:** `pages/cv.html` and `pages/enumbers.html` become `.adoc` Pages (added in #13). Pelican put their `<body>` into the theme's page layout and made their slugs from their `<title>`. So each new Page gets:
  - the `<title>` as its title;
  - Pelican's slug of it as `:page-slug:`, such as `duncan-locks-resume`;
  - the `<meta name="description">` as `:description:`;
  - the body in a `++++` passthrough block.

  `--only` takes these `.html` files too.
- **Site files:** it adds `site.toml` (from `pelicanconf.py` and `publishconf.py`, with `url_style = "html"` and `EXTRA_PATH_METADATA` as `[static_urls]`) and `content/posts/_attributes.adoc` (`:page-layout: article`), and copies the theme into `themes/`.

It prints what it changed and anything that needs a person.
