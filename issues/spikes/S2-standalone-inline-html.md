# S2: Rendering inline content on its own as HTML

**Type:** spike · **Blocks:** [#22](../22-listings.md) · **Time box:** 1 day

**Status:** done (2026-12-19). acdc has no inline entry point, and v1 doesn't need one: plain text from `InlineTextTransform` matches acdc's heading HTML for all 139 titles. Summaries follow the plan's rule with a 140-word budget, two extra rules and an HTML cleaning pass. See `spike/RESULTS.md` §14, plan §3 "Page summaries" and "Page titles", and [U3](../upstream/U3-ask-inline-html.md).

Spike code is thrown away. Findings go in a new section of `spike/RESULTS.md`, and decisions go in the plan.

## Question

Listings, menus and Feeds show Page titles, and titles can contain inline markup (`code`, emphasis). Subtree rendering covers sections and runs of top-level blocks only. `InlineTextTransform` gives plain text. Is there a supported way to render a title's inlines as HTML on their own? This spike also settles the open question of Listing summaries.

## Method

- Look for a public inline-rendering entry point in `acdc-converters-html` or `converters/core`.
- If there's none, try rendering the document title through the converter and extracting it, and judge whether that's robust.
- Measure how many titles in `refs/content` contain markup at all.
- Listing summaries: compare Pelican's first 140 words with the plan's `:description:`, then `[abstract]`, then preamble, on 10 posts in the home Listing.

## Output

- A recommended way to get title HTML, or a decision to use plain text in v1.
- A decision on how Listing summaries are chosen and truncated, recorded in the plan.
