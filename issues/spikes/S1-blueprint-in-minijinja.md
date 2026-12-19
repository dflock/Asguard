# S1: Can `blueprint` run in MiniJinja?

**Type:** spike · **Blocks:** [#10](../10-port-blueprint.md) · **Time box:** ½ day

**Status:** done (2026-12-18). Yes: two template edits are needed, and the 8 filters are ported. See `spike/RESULTS.md` §13. The rest is folded into [#10](../10-port-blueprint.md).

Spike code is thrown away. Findings go in a new section of `spike/RESULTS.md`, and decisions go in the plan.

## Question

`refs/blueprint/templates` has 27 Jinja2 templates. They use standard tags apart from webassets' `{% assets %}` (twice, in `base.html.j2`), plus Pelican-specific filters. Before porting, find out what MiniJinja lacks and what each custom filter does.

## Method

- Load every template into a MiniJinja `Environment` with stub data, and record each error.
- Check `striptags`, `groupby`, `sort` with attributes, and the `d` alias for `default`.
- Find each custom filter's definition (`extra_jinja_filters`, `pelicanconf.py`): `sidebar_date_format`, `archive_date_format`, `month_name`, `tagsort_name`, `tagsort_count`, `rating`, `index_template` and `typogrify_amp`.
- Decide what replaces `{% assets %}`: plain `<link>` tags to copied files is the default (no bundling in v1).

## Output

- A list of filters and tags to implement, each with its Pelican behaviour.
- Any template construct that MiniJinja can't express, with a workaround.
- If nothing is hard, fold the rest into #10.
