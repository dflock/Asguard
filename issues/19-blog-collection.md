# #19: Blog Collection and permalinks

**Milestone:** M3 · **Depends on:** [#13](13-urls.md) · **Plan:** §4 Collections and permalinks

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
