# html: syntax highlighting rebuilds syntect's syntax and theme sets for every listing block

**Type:** performance bug · **Crate:** `acdc-converters-html` (`highlighting` feature)

## Summary

When `source-highlighter` is set, the HTML converter builds a fresh syntect
`SyntaxSet` for every listing or source block, and in the default inline mode a
fresh `ThemeSet` too. Each new `SyntaxSet` also has to recompile the
highlighted language's regular expressions, because syntect compiles them
lazily and caches them inside the set. A real-language block therefore costs
about 30 ms, almost all of it repeated setup. Sharing one copy of each set per
process removes that cost and produces byte-identical output.

## Where

`converters/html/src/syntax.rs`, unchanged on `main` (`9d76095f`) and on
`parser-model-refactor` (`efc069e7`):

| Function | Builds | How often |
|---|---|---|
| `highlight_code` | `SyntaxSet::load_defaults_newlines()` | Once per block highlighted |
| `highlight_code_inline` | `ThemeSet::load_defaults()` | Once per block in inline mode (the default) |
| `source_highlight_colour` | `ThemeSet::load_defaults()` | Once more per block that uses `highlight=` or `linenums` |
| `highlight_css` | `ThemeSet::load_defaults()` | Once per document in class mode (`highlight-css=class`) |

`highlight_code` is reached from `render_pre_code` (`lib.rs`), which handles
every listing block when `source-highlighter` is set, including plain `----`
listings with no language (they are highlighted as `text`), plus source and
listing-styled paragraphs.

syntect 5.3.0 (the version in `Cargo.lock`) compiles regexes lazily:
`parsing/regex.rs` stores each compiled regex in a `OnceCell` inside the
`SyntaxSet`, so the work is lost when the set is dropped at the end of the block.

## Measurements

The stock `acdc` CLI built from `7d533021` with `--features highlighting`,
before and after the patch. Release builds, Rust 1.98.1, Linux, 8 threads; each
figure is the best of three runs. (Upstream `main` has no converter, parser or
CLI changes since `7d533021`, and doesn't currently build with Cargo 1.98.1; see
the note at the end.)

**One document with N source blocks** (`acdc convert -e -a source-highlighter=syntect -o -`):

| Blocks | Language | Before | After |
|---|---|---|---|
| 1 | Rust | 0.037 s | 0.035 s |
| 20 | Rust | 0.607 s | 0.043 s |
| 20 | Bash | 0.676 s | 0.042 s |
| 20 | Python | 0.495 s | 0.040 s |
| 200 | plain `----` listings (no language) | 0.176 s | 0.006 s |

The plain-text syntax has few regexes, so plain listings cost much less per
block (about 0.9 ms) than real languages (about 30 ms), but both grow
linearly with the number of blocks.

**A real 140-page site** (56 pages with highlighted code), converted in one
`acdc convert -a source-highlighter=syntect <files…>` run:

| | Before | After | Highlighting off |
|---|---|---|---|
| 8 threads (CLI default) | 0.96 s | 0.15 s | 0.04 s |
| 1 thread (`RAYON_NUM_THREADS=1`) | 3.47 s | 0.49 s | 0.12 s |

**Memory.** The trade-off is that the sets, and the regexes compiled for every
language used, now stay in memory for the life of the process. For the site above:

| Peak RSS | Before | After |
|---|---|---|
| 1 thread | 27 MB | 71 MB |
| 8 threads | 103 MB | 97 MB |

With one thread the cached regexes add about 44 MB. With several threads,
memory use goes down, because each thread no longer holds its own set.

## Output is unchanged

For each configuration, both builds converted the same input file with
`SOURCE_DATE_EPOCH` set, and the HTML and stderr were compared byte for byte:

- **A test document** covering a Rust block with a callout, a plain listing, a
  Python block with `highlight=2,linenums`, and an unknown language. Six
  configurations, all identical:
  - inline mode
  - class mode
  - `highlight-style=Solarized (dark)`
  - `highlight-style=no-such-theme`
  - `dark-mode`
  - class mode with `dark-mode`
- **All 140 pages of the site above**, in inline and class mode: 280 of 280
  conversions identical.

## Proposed fix

Share both sets through `LazyLock` statics (`std`, stable since Rust 1.80;
acdc's MSRV is 1.88). `SyntaxSet` and `ThemeSet` are `Sync`, and every use is
read-only. The full patch is attached (`01-html-cache-syntect-sets.patch`,
+22/−14 lines, one file). The core of it:

```diff
 #[cfg(feature = "highlighting")]
-use syntect::parsing::SyntaxSet;
+use syntect::{highlighting::ThemeSet, parsing::SyntaxSet};
+
+/// syntect's bundled syntax and theme sets are expensive to build: loading
+/// them deserializes embedded binary dumps, and each syntax compiles its regular
+/// expressions on first use and keeps them inside the set. Share one copy per
+/// process instead of rebuilding them for every highlighted block.
+#[cfg(feature = "highlighting")]
+static SYNTAX_SET: std::sync::LazyLock<SyntaxSet> =
+    std::sync::LazyLock::new(SyntaxSet::load_defaults_newlines);
+#[cfg(feature = "highlighting")]
+static THEME_SET: std::sync::LazyLock<ThemeSet> = std::sync::LazyLock::new(ThemeSet::load_defaults);
```

```diff
-    let syntax_set = SyntaxSet::load_defaults_newlines();
+    let syntax_set: &SyntaxSet = &SYNTAX_SET;
```

The three `ThemeSet::load_defaults()` calls become `&THEME_SET` (or `THEME_SET`
directly), and the `&syntax_set` arguments become `syntax_set`.

Checked on the patched tree:

- `cargo fmt --all -- --check`: clean
- `cargo test -p acdc-converters-html --features highlighting`: 824 passed
- `cargo clippy --no-deps -p acdc-converters-html --features highlighting -- --deny clippy::pedantic --deny clippy::todo`: no warnings
- `git diff --check`: clean
- The patch applies cleanly to `main`. On `parser-model-refactor`, plain
  `git apply` fails, but `git apply -3` applies it cleanly.

Not checked: the `wasm32-unknown-unknown` build used by `acdc-editor-wasm`,
which also enables `highlighting`. I don't have that target installed.
`std::sync::LazyLock` is available on that target, so I don't expect a problem,
but it would be worth a CI run.

I'm happy to open a PR against whichever branch you prefer.

## Note: `main` doesn't build with Cargo 1.98.1

Unrelated to this issue, but it came up while testing: on `main` at `9d76095f`,
Cargo 1.98.1 rejects the workspace manifest because `acdc-mcp/Cargo.toml` has
`chrono = { workspace = true, default-features = false, features = ["std"] }`:

```text
error inheriting `chrono` from workspace root manifest's `workspace.dependencies.chrono`
`default-features = false` cannot override workspace's `default-features`
```
