# #10: Port the `blueprint` theme

**Milestone:** M1 · **Depends on:** [#9](09-render-and-layouts.md), [S1](spikes/S1-blueprint-in-minijinja.md) · **Plan:** §0 Profiles, theme and preview

## Why

The site's own theme is the first theme, and the real test of the template data model.

## Scope

- Port the 27 templates (S1, `spike/RESULTS.md` §13). Only two edits are required: replace `{% assets %}` in `base.html.j2` with plain `<link>` tags, and replace `self._TemplateReference__context.name` with a template-name variable.
- Decide whether to rename Pelican's settings (`SITENAME`, `SITE_LINKS` and so on) to Asguard's `site` and `page` structure, or to provide them under their old names.
- Give the 8 custom filters a home (built-in date formatting with ordinal suffixes, `rating`, `typogrify_amp` and so on); S1 has Rust ports of all of them.
- Mark HTML-valued settings (icons, colophon) as safe; Page HTML is passed as safe.
- Fix the two `period_archives.html.j2` bugs (month heading, grouping by year).
- Commit the generated icon sprite sheet as a theme Asset.
- Copy theme assets unchanged; no bundling or fingerprinting.
- The theme lives with the site, not in Asguard.

## Done when

- The article, page and review layouts look right on one Page each, with no double-escaped HTML.
- Listing templates may stub data until M3.
