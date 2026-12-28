# #7: Header metadata

**Milestone:** M1 · **Depends on:** [#3](03-parser-converter-config.md) · **Plan:** §4 Header as metadata, §0 Content migration

**Status:** implemented (2026-12-28) in `asguard_core::meta`; reference in `docs/page-metadata.md`. New `site.toml` keys `timezone` and `author`. "Done when" was checked with the migration's metadata rules applied in memory, since `refs/content` isn't migrated yet; that check found gaps in the migration rules, recorded in #11.

## Why

Page metadata comes from the AsciiDoc header, not front matter.

## Scope

- Title and subtitle; author from the header or the site default.
  - The Page title is plain text from `InlineTextTransform` (`rendered()`, `decode_char_refs(true)`). acdc splits titles at the last `: `, so join the subtitle back on: `Review: Florence + the Machine Gig…` would otherwise become `Review` (S2).
- `page-*` attributes from the header only, exposed without the prefix.
- Lifecycle dates: `:page-draftdate:`, `:page-pubdate:`, `revdate` from `:revdate:` or the revision line; parse with times and offsets, converted to the site timezone.
- `:description:` and `:keywords:`; `:keywords:` as the fallback for Tags.
- Warning when dates are out of order.

## Done when

- Every converted Page in `refs/content` yields a title, a publication date and a slug with no warnings, except deliberate ones.
