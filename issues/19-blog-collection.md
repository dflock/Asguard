# #19: Blog Collection and permalinks

**Milestone:** M3 · **Depends on:** [#13](13-urls.md) · **Plan:** §4 Collections and permalinks

## Why

Posts keep `/blog/{year}/{month}/{day}/{slug}/`.

## Scope

- `[collections.<name>]` with path, permalink pattern and sort order.
- Placeholders `{slug}`, `{year}`, `{month}`, `{day}`, `{collection}`, `{<page attribute>}`.
- Publication date from `:page-pubdate:` or a date prefix in the file name; missing or unparseable dates are errors; times converted to the site timezone.

## Done when

- Every post URL matches Pelican's.
