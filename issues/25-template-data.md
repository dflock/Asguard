# #25: Template data, and the stats layout and charts

**Milestone:** M3 · **Depends on:** [#12](12-site-model.md), [#18](18-word-count.md), [#10](10-port-blueprint.md) · **Plan:** §4 Theme template overrides (variables), §0 Page data

## Why

The theme needs a stable view of Pages and the site, not the AST.

## Scope

- `page`: metadata, TOC entries as data, Open Graph fields. Related Pages and the theme's Series are #31.
- Value shapes from S1: dates as objects (`year`, `month`, `day`, `isoformat()`); a paginator page with methods (`has_previous()` and so on); Tags and Categories that print as their name, have `url` and `slug`, and define `custom_cmp` so `|sort` works; the template name and output path in every context.
- Titles are plain text: the title plus `: ` and the subtitle when acdc split one off (23 pages have one). Never `header.title()` alone (S2).
- `site`: menus; `site.pages`, the Pages this build publishes; `site.drafts`, the Drafts it doesn't publish (empty with `publish_drafts`, when they're in `site.pages`). Each item has the same fields as `page`, apart from `content`: Word Count, reading time, dates as objects, the Draft and Unlisted flags, title, URL, source, Tags and Page attributes. So a theme can find a Series by `attributes.series` (#31).
- A generic thousands-separator filter, if MiniJinja's formatting can't print `44,711`. Nothing stats-specific goes into Asguard.
- In the site (the worktree until cutover), no Python:
  - `site_stats.adoc` keeps its prose, sets `:page-layout: stats`, and gives the chart captions as Page attributes;
  - the `stats` layout computes the table `proc_stats.py` made (counts, Word Counts and averages for published posts, Drafts and both; the earliest, latest and longest post) from `site.pages` and `site.drafts`, with MiniJinja's built-in filters;
  - a `charts.html.jinja` macro file in the theme draws the four charts as inline SVG: posts per year (published, Draft and total), words per post, cumulative words and cumulative posts. Years with no posts show as 0, without hand-written rows;
  - the hand-drawn look is an SVG filter (`feTurbulence` and `feDisplacementMap`) and Humor Sans as a theme Asset, if its licence allows; colours come from CSS;
  - each chart has a `<title>`, a `<desc>`, and its numbers in a table inside `<details>`;
  - retire `stats.sh`, `stats.csv`, `proc_stats.py`, `stats.adoc`, the plot scripts, `index_data.py`, `make_plots.sh`, the plot SVGs in `images/pages/`, and `tasks.py`'s `update_stats`.

## Done when

- The stats page renders with real titles and URLs, and its numbers and charts match `asguard index --json` for the same build.
- No listing shows a Draft in a published build.
- Building the site needs no Python.
