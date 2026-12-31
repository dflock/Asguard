# #10: Port the `blueprint` theme

**Milestone:** M1 · **Depends on:** [#9](09-render-and-layouts.md), [S1](spikes/S1-blueprint-in-minijinja.md) · **Plan:** §0 Profiles, theme and preview

**Status:** implemented (2026-12-30) in `themes/blueprint/`, with the `extra` and `html_variant` settings, theme Assets in `asguard build`, and the `date`, `ordinal` and `absolute_url` filters (`asguard_render::filters`); reference in `docs/layouts.md` and `themes/blueprint/ASGUARD.md`.

## Why

The site's own theme is the first theme, and the real test of the template data model.

## Scope

- Port the 27 templates (S1, `spike/RESULTS.md` §13). Only two edits are required: replace `{% assets %}` in `base.html.jinja` with plain `<link>` tags, and replace `self._TemplateReference__context.name` with a template-name variable.
- Decide whether to rename Pelican's settings (`SITENAME`, `SITE_LINKS` and so on) to Asguard's `site` and `page` structure, or to provide them under their old names.
- Give the 8 custom filters a home (built-in date formatting with ordinal suffixes, `rating`, `typogrify_amp` and so on); S1 has Rust ports of all of them.
- Mark HTML-valued settings (icons, colophon) as safe; Page HTML is passed as safe.
- Fix the two `period_archives.html.jinja` bugs (month heading, grouping by year).
- Commit the generated icon sprite sheet as a theme Asset.
- Copy theme assets unchanged; no bundling or fingerprinting.
- The theme lives with the site, not in Asguard.

## Decided (2026-12-30)

- **Where the theme lives:** inside the Site Directory, with no submodule and no theme outside the site. A theme folder or template that leads outside the Site Directory through a symlink is refused, so a clone of the site builds on its own.
- **Working copy:** for now the port is done in `themes/blueprint/` in this repository. It's a copy of the working tree of `~/Projects/blueprint` on 2026-12-30: branch `version_two` at `765dea6`, with its uncommitted CSS changes and 20 untracked font files, without `.git`. It can be merged back into the blueprint repository later. At the cutover (#11) it moves into the site.
- **Licence:** blueprint is AGPL-3.0 (`themes/blueprint/LICENSE.txt`), unlike Asguard's MIT OR Apache-2.0. The theme isn't part of any Asguard crate.

## Done (2026-12-30)

- **Templates** use Asguard's names: `site.*`, `site.extra.*` for the theme's own settings (the free-form `[extra]` table in `site.toml`), `page.*` and `content`. There's no Pelican compatibility layer. `themes/blueprint/ASGUARD.md` lists the `[extra]` keys and Page attributes the theme reads.
- **Filters:** Asguard has generic `date`, `ordinal` and `absolute_url` filters, plus MiniJinja's `tojson`. `rating`, `typogrify_amp`, the icon markup and the date formats are macros in `templates/macros.html.jinja`. Typogrify's `caps` spans are gone, as plan §0 decided.
- **Undefined values are chainable**, so `site.extra.twitter.card` is empty, not an error, when a site has no `twitter` table.
- **Assets:** `static/` is copied to `output/theme/`, with no hash. A Page or Static File at the same path wins. The 17 stylesheets are linked one by one, in the order webassets bundled them. The icon sprite sheet is `static/images/icon_sheet.svg`, copied from the site.
- **`html_variant = "semantic"`** in `site.toml` makes acdc write html5s markup. The CSS was written for it; with the standard markup, the review's lead paragraph and figure captions are wrong.
- **Highlighting:** the theme links `site.highlight_css`, Asguard's stylesheet for the site's `highlight-style`. `css/giallo-one-dark-pro.css` is from an older giallo, with class names acdc no longer writes, so it isn't linked.
- **Fixes on the way:** the article's JSON-LD is valid JSON now; `period_archives` groups by month and names the month; `tags` and `categories` had a comment inside a tag. Reviews get a "Date:" row with the gig date, since `page.pubdate` is now the review's own date (#7).
- **Shared:** the related-posts block is one include, `related-posts.html.jinja`, for articles and reviews.
- **Checked** with headless Firefox on a scratch copy of `refs/content`: the review, a post and a page match Pelican's look, apart from the stubs below and the URLs (#13). `crates/render/tests/blueprint.rs` builds a post, a review and a page with the theme, and renders each Listing template with stub data.
- **Stubs until later issues:** Categories (#21), related posts and series (#20), word count (#18), the sidebar table of contents (#25), Listings (#21, #22).
- **Not done:** the footer still says "Powered by Pelican". The Pelican-only files (`README.md`, `pyproject.toml`, `poetry.lock`) were copied with the rest.

## Done when

- The article, page and review layouts look right on one Page each, with no double-escaped HTML.
- Listing templates may stub data until M3.
