# #25: Template data and the stats layout

**Milestone:** M3 · **Depends on:** [#12](12-site-model.md), [#18](18-word-count.md), [#10](10-port-blueprint.md) · **Plan:** §4 Theme template overrides (variables), §0 Page data

## Why

The theme needs a stable view of Pages and the site, not the AST.

## Scope

- `page`: metadata, TOC entries as data, Open Graph fields, Series and Related Pages.
- Value shapes from S1: dates as objects (`year`, `month`, `day`, `isoformat()`); a paginator page with methods (`has_previous()` and so on); Tags and Categories that print as their name, have `url` and `slug`, and define `custom_cmp` so `|sort` works; the template name and output path in every context.
- Titles are plain text: the title plus `: ` and the subtitle when acdc split one off (23 pages have one). Never `header.title()` alone (S2).
- `site`: menus, `site.pages` with Word Count, dates, Draft flag, title and URL.
- The site's `stats` layout computes its numbers with MiniJinja filters; retire `stats.sh`, `stats.csv`, `proc_stats.py` and `stats.adoc`.

## Done when

- The stats page renders with real titles and URLs.
