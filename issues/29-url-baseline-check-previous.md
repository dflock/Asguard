# #29: URL baseline and `asguard check --previous`

**Milestone:** M4 · **Depends on:** [#13](13-urls.md), [#26](26-sitemap.md) · **Plan:** §4 Collections and permalinks, §0 Cutover gate

## Why

URL equality is the cutover gate.

## Scope

- Capture Pelican's published URL set (sitemap plus a listing of the output folder).
- `asguard check --previous <sitemap-or-list>` reports URLs nothing produces any more, minus declared changes.

## Done when

- The report is empty for the migrated site, apart from declared changes.
