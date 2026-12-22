# S3: Do Pelican-compatible slugs come out identical?

**Type:** spike · **Blocks:** [#21](../21-taxonomies-slugs.md) · **Time box:** ½ day

**Status:** done (2026-12-20). The `slug` crate gives Pelican's slug for all 166 Tags and 7 Categories (169 distinct strings), and matches every published Tag and Category URL. Use `slug::slugify`, with no override table. For new values its output differs from Pelican's on punctuation, `_` and emoji, and that output is preferred. See `spike/RESULTS.md` §16.

Spike code is thrown away. Findings go in a new section of `spike/RESULTS.md`, and decisions go in the plan.

## Question

Tags such as `Sigur Rós`, `Paweł Kuna`, `Florence + the Machine` and `Nick Cave & Warren Ellis` must keep their Pelican URLs. Pelican transliterates with Python's `unidecode`. The Rust candidate is `deunicode`, which is close but not guaranteed identical.

## Method

- Collect every `:slug:`, Tag and Category value in `refs/content`.
- Compute Pelican's slug for each with Pelican's own `slugify` and default settings.
- Compute the Rust slug with `deunicode` and the same regex steps.
- Compare them, and compare with the URLs in Pelican's published output.

## Output

- The list of mismatches, if any.
- A decision for #21: `deunicode` as-is, `deunicode` plus a small override table, or explicit slugs in content.
