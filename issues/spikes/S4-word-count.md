# S4: Word Count from a Document

**Type:** spike · **Blocks:** [#18](../18-word-count.md) · **Time box:** ½ day

**Status:** done (2026-12-22). acdc's traversal and plain-text APIs produce Word Count with a short inline walker. Count whitespace tokens with a letter or digit. Published total: 49,722 in `stats.csv`, 43,435 as Word Count. See `spike/RESULTS.md` §18.

Spike code is thrown away. Findings go in a new section of `spike/RESULTS.md`, and decisions go in the plan.

## Question

The glossary defines Word Count as the words a reader reads, after includes and conditionals, excluding code, literal text, passthroughs, comments and metadata. Check that acdc's read API can produce it, and how far it differs from the old `stats.csv`.

## Method

- Walk a Document with `descendants()`, skipping listing, source, literal, passthrough and comment blocks, and collect text with `InlineTextTransform`.
- Decide how to count words: Unicode word boundaries, or whitespace splitting.
- Compare with `refs/content/stats/stats.csv` on 10 posts, including the longest (Reddit automatons) and one with large code blocks.

## Output

- A counting rule precise enough to implement.
- The comparison table in `spike/RESULTS.md`.
