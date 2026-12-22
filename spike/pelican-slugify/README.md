# Pelican's slugify, on its own

A copy of the code Pelican uses to make Tag, Category and page slugs, a list of test phrases, and a harness. It exists to check what Pelican does to a phrase, and to compare that with the Rust `slug` crate, which Asguard uses (`spike/RESULTS.md` §16).

| File | What it is |
|---|---|
| `pelican_slugify.py` | `slugify`, `SLUG_REGEX_SUBSTITUTIONS` and `ensure_metadata_list` (how `:tags:` is split), copied unchanged from Pelican 4.11.0, the version in duncanlock.net's `uv.lock`. Pelican is AGPL-3.0; the file header gives the source lines. |
| `phrases.txt` | 274 phrases: every Tag and Category name in `refs/content`, S3's names in many scripts, punctuation cases, and HTML and entities |
| `expected.tsv` | Pelican's slug for each phrase. It was checked against an installed Pelican 4.11.0 on 2026-12-20 and matched all 274 rows. |
| `harness.py` | The harness. `uv` reads its dependencies from the script: `unidecode==1.4.0` and `markupsafe==3.0.2`, both pinned to the site's lockfile. |

```sh
uv run harness.py                   # phrase → Pelican slug
uv run harness.py other.txt         # your own phrases, one per line
uv run harness.py --compare         # add the Rust `slug` crate and the spike's Pelican-rules function (`spike/src/bin/slugs.rs`)
uv run harness.py --diff            # the same, only rows where they differ
uv run harness.py --check           # the copy still gives expected.tsv
uv run harness.py --write-expected  # regenerate expected.tsv after editing phrases.txt
```

`--compare` and `--diff` run the spike's `slugs` binary, so build it first: `cargo build --release --bin slugs` in `spike/`.

## What Pelican does

1. Strip HTML tags and unescape entities (MarkupSafe `striptags`), collapsing whitespace.
2. Apply NFKC normalisation.
3. Transliterate to ASCII with `unidecode`. Characters it can't map, including emoji, are dropped.
4. Delete every character that isn't a letter, digit, `_`, whitespace or `-`.
5. Trim, and collapse runs of whitespace and `-` into one `-`.
6. Lower-case.

Step 4 is where Pelican and the `slug` crate part ways. Pelican deletes punctuation, so `Node.js` becomes `nodejs`. The crate turns it into a separator, so `Node.js` becomes `node-js`. The crate also turns `_` into `-`, keeps no leading or trailing `-`, and names emoji rather than dropping them. It doesn't strip HTML or decode entities. Asguard would pass it plain text, so that matters only if a value contains markup.

On 2026-12-20 the `slug` crate matched Pelican on 244 of the 274 phrases, including every Tag and Category name on the site.
