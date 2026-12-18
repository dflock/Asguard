# Feedback on #504 (extensions mechanism) from a static site generator

**Type:** review comment on PR #504 · **Status:** posted 2026-12-05, answered by
the maintainer 2026-12-06, follow-up on the asset and index-anchor resolvers
posted 2026-12-06. Status below is checked against acdc `main` at `c09d018db`
(2026-12-13).

#504 was split and merged as #551 (read-only document views), #565 and #566
(parser extensions, which replaced #552), #553 (converter and CLI hooks) and
#554 (reference normalizers, restored after this comment). The
maintainer closed #504 as superseded on 2026-12-09, and said they had taken "a
bunch" of these requests as follow-ups in their ticket tracker, to sort "in the
coming days". None of the open asks below has landed yet.

## Context

I'm building a static site generator on acdc. It parses every page in parallel,
builds a site-wide index (titles, IDs, captions, bibliography entries), then
renders each page with the HTML converter in embedded mode. It needs to take
part in rendering in three places:

- **Cross-page links.** `xref:guide/install.adoc#prereqs[]` should point at the
  page's published URL, and empty link text should come from the target
  section's title, which only the site index knows.
- **Site-wide references.** A plain `<<knuth84>>` should resolve to a shared
  bibliography page when the current page doesn't define that ID.
- **Theme overrides.** A theme should be able to restyle one kind of block, such
  as admonitions, and keep acdc's HTML for everything else.

## Status of the asks

| # | Ask | Status on `main` |
|---|---|---|
| 1 | Block renderers for every block kind, or declared kinds | **Done.** `BlockRenderer::with_contexts` (`converters/core/src/render.rs:114`) takes any `BlockContext`; undeclared blocks never reach `accepts`. `HtmlRenderHost::render_children` (`render.rs:278`) keeps a replaced container's content. Nested blocks go through the renderers again |
| 2 | Conversion-time xref resolver: URL and link text, for inter-document targets and local targets the page doesn't define | **Promised.** The maintainer plans it after the merges, as a non-breaking addition. Normalizers are back (#554), but can't read the catalog or supply text (`acdc-parser/src/extensions/reference_normalizer.rs`) |
| 3 | Links in generated content | **Accepted for later.** `InlineSpec`, which inline macros now share with generated blocks, has no link variant yet. `DocumentEditor::replace_source` does produce links, in paragraphs only (see "Workarounds") |
| 4 | Warn on unknown block macro names | **Done.** `OptionsBuilder::with_unknown_block_macro_warnings` (`acdc-parser/src/options.rs`), CLI `--warn-unknown-block-macros`. Located, follows includes, skips registered names. Inline macros aren't checked |
| 5 | Default output as a string | **Half done.** Converters capture output without forking a visitor (`acdc_converters_core::output::CaptureOutput`), but `HtmlRenderHost` doesn't expose capture to renderers |
| — | Render one section with document-wide numbers and footnotes (for book chunking) | **Done.** `Converter::convert_subtree_to_writer` / `convert_subtree_to_string` (`converters/html/src/lib.rs:421`) with `Subtree::Section` or `Subtree::Blocks` |
| — | Asset and index-anchor resolvers | **Asked about by the maintainer; answered.** See "Follow-up" below |

Also on `main` as a result: `relfileprefix` and `relfilesuffix` apply in every
backend, using the parsed xref syntax, and `convert_to_writer_with_extensions`
expands inline macros.

## Correction to the original comment

Gap 3 said `list-of::` "shows a second limit: its entries are lines in one
paragraph … rather than list items", and asked for a way to generate list items.
That was wrong: `BlockBuilder::unordered_list` already took `InlineSpec` items,
including same-document `Display` links, at the reviewed commit. `list-of::`
uses hard breaks on purpose, to match asciidoctor-lists. The maintainer pointed
this out. The remaining ask is only a hyperlink variant (target plus literal
label) in `InlineSpec`.

## Workarounds checked

`spike/src/bin/extensions.rs` exercises these against `c09d018db`:

- **Links from a block macro:** defer the macro, then call
  `replace_placeholder` with a paragraph and `replace_source` with link markup
  on the same target. This works only for paragraphs, and xrefs added this way
  don't go through reference normalizers.
- **`{{ default }}`:** split the template at the marker and write the halves
  around `Next::render`.

## Remaining asks, in order

1. **The conversion-time resolver** (ask 2). It would be called for each xref to
   another document and each local ID the page doesn't define, receive the
   target and the xref's `SourceLocation`, and return an optional URL and
   optional literal link text. It also maps in-book anchors to chapter pages
   when a book is split with `convert_subtree_*`.
2. **Capture on the render host** (ask 5), for example
   `HtmlRenderHost::capture(|host| ...) -> String` or `Next::render_to_string()`.
   The capture machinery exists; only the host method is missing.
3. **A hyperlink variant** in `InlineSpec` (ask 3).
4. **Asset and index-anchor resolvers** (follow-up). Not blocking.
5. Optional: unknown *inline* macro warnings, matching the block-macro option.

## Follow-up: asset and index-anchor resolvers (posted)

- **Asset resolver.** A converter-side callback wherever acdc turns an asset
  target into a URL (block and inline images, video and audio sources,
  posters). It receives the target as written, the asset kind, the `imagesdir`
  in effect and the `SourceLocation`, and returns an optional URL. Example:
  `image::diagrams/flow.svg[]` with `:imagesdir: ../images` in
  `guide/install.adoc`, published at `/guide/install/`, renders as
  `../images/diagrams/flow.svg`, which resolves to a missing path from the
  folder-style URL. The site wants `/assets/flow.3f2a9c.svg`. Responsive
  markup (`srcset`, `<picture>`) changes the element, not the URL, so it's a
  block renderer for images, not part of this ask.
- **Index-anchor resolver.** Index terms get `_indexterm_N` from a
  per-document counter (`converters/html/src/lib.rs`, `add_index_entry`). Adding
  a term earlier in a page renumbers every later anchor, so a site-wide index's
  links churn, and the site has to reproduce a private counter to predict IDs.
  Ask: a callback returning the anchor ID for each term, or deterministic IDs
  readable from the AST (for example `IndexTermRef::anchor_id()`) that the
  converter also uses.

## Measurements quoted in the comment

October prototype that offered every block (except attribute entries and
comments) to a hook, 14,000 pages, single-threaded, highlighting off:

| Variant | Run 1 | Run 2 |
|---|---|---|
| No hooks | 1.449 s | 1.510 s |
| Hook installed, declining every block (282,800 calls) | 1.484 s | 1.471 s |
| Hook resolving links and wrapping admonitions | 1.514 s | 1.500 s |
