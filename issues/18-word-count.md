# #18: Word Count and reading time

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md), [S4](spikes/S4-word-count.md) · **Plan:** GLOSSARY Word Count, §0 Page data

**Status:** implemented (2027-01-01). Indexing counts every Page's words with S4's walk and rule (`asguard_core::words`, `docs/layouts.md` "Word Count"). `page.word_count` and `page.reading_minutes` are in templates and in `asguard index --json`. Reading time is Word Count ÷ `words_per_minute` (default 250, as Pelican's `post_stats`), rounded up. The four plot scripts in the worktree's `content/stats/` read `asguard index --json` through a shared `index_data.py`, and `make_plots.sh` writes `index.json` first. This is interim: #25 draws the charts in the theme and retires the scripts, so the site needs no Python. They ran with pandas 3.1, seaborn 0.13 and matplotlib 3.11 in a scratch virtualenv. On the worktree, 64 published posts have 44,711 words.

The S4 sample posts, with the spike's walk on `refs/content` and Asguard on the migrated worktree:

| Post | Spike | Asguard | Title words |
|---|---|---|---|
| Reddit automatons | 3,776 | 3,784 | 8 |
| Using Windows after 15 years on Linux | 2,824 | 2,831 | 7 |
| Sunshine Coast kayak trip | 2,467 | 2,475 | 8 |
| Smart guide to Stack Overflow | 2,535 | 2,544 | 9 |
| Better figures and images plugin | 1,412 | 1,418 | 6 |
| Switching to Compton in XFCE | 853 | 865 | 12 |
| Useful Thunar custom actions | 675 | 679 | 4 |
| Florence + the Machine review | 398 | 405 | 7 |
| Sigur Rós review | 363 | 370 | 7 |
| Thanks, David Peter | 409 | 413 | 4 |

Every difference is the title. Pelican's posts set it with `:title:`, which the spike didn't read; the migration made it the document title, which Word Count includes. Without the title, all ten match exactly.

Decided while doing this: every Page is counted, Drafts and Unlisted Pages too; the field is `reading_minutes`, as the theme already used; an xref with no text counts acdc's fallback text, because Indexing runs before the Site Model is complete. Counting adds about 5% to Indexing on the perf corpus.

## Why

One honest number for both statistics and reading time.

## Scope

- Implement the counting rule from S4 (`spike/RESULTS.md` §18) during Indexing:
  - walk `DocumentRef::descendants()`, reading titles, captions, paragraphs, list items and terms, verse content, quote attribution and citation, and footnote definitions;
  - walk inlines, skipping footnote and callout markers, anchors, inline images and icons, concealed index terms, inline STEM and raw passthroughs, and use `InlineTextTransform` for the rest;
  - count whitespace tokens that contain a letter or digit.
- Reading time from Word Count at a configurable rate.
- Expose both in the Site Model and templates.
- Add `word_count` and `reading_time` to `asguard index --json` (#17), keeping schema 1.
- Rewrite the four plot scripts in the site's `content/stats/` to read `asguard index --json` instead of `stats.csv`. `stats.sh`, `stats.csv`, `proc_stats.py` and `stats.adoc` stay until #25.

## Done when

- Counts for the S4 sample posts match the spike's figures.
- The plot scripts read `asguard index --json` (moved from #17).
