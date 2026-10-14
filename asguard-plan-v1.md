# AsciiDoc-Native Static Site Generator in Rust: High-Level Plan

## Guiding Idea

Most static site generators treat markup as a black box that turns into an HTML string, then add site features on top. This project instead treats the **AsciiDoc document model as the site model**:

- Attributes become page and site metadata.
- The section tree becomes navigation.
- Anchors become a global, validated link graph.
- Macros become the extension system.

That is what makes AsciiDoc worth choosing over Markdown, and it is where the project should put its identity.

---

## 1. Foundations: acdc

[acdc](https://github.com/nlopes/acdc) is an AsciiDoc parser and converter written in Rust using a PEG grammar. `acdc-parser` parses a string or file into an AST, with options such as safe mode, and has an optional `network` feature for remote includes. The repository also contains an HTML5 converter whose output is checked by diffing against Asciidoctor, so it aims for Asciidoctor-compatible HTML.

Expect gaps and plan to contribute upstream. The parser README lists tables as basic support and notes some list-continuation edge cases.

**First step:** run a corpus of real-world `.adoc` files through acdc before committing to the architecture, and check what extension hooks the HTML converter exposes.

---

## 2. Architecture

A Cargo workspace with three main crates:

- **core**: site model and build pipeline
- **render**: AST transforms, HTML conversion and templating
- **cli**: a thin command-line front end

### Build pipeline

1. **Discover**: walk the content tree. Files prefixed with `_` or in a `partials/` directory are include-only and never become pages.
2. **Parse**: parse in parallel with rayon. Record every resolved `include::` into a dependency graph.
3. **Index**: build a site-wide registry of every document, section ID, anchor, index term, footnote and attribute set.
4. **Resolve**: validate cross-document xrefs against the registry and compute output URLs.
5. **Render**: transform each AST, convert it to HTML, and pass it through layout templates.
6. **Emit**: write pages, plus feeds, sitemap, search index and the generated term index.

Separating indexing from rendering is the key decision. Every page can know about every other page's titles, anchors and attributes before any HTML is written.

---

## 3. Taking Advantage of AsciiDoc Features

### Document header instead of YAML front matter

The `= Title`, author line, revision line (version, date, remark) and `:attribute:` entries are the metadata, so no front matter is needed.

- Adopt an Antora-style `:page-*:` prefix for SSG-specific keys (`:page-layout:`, `:page-tags:`, `:page-draft:`).
- Map standard attributes like `:description:` and `:keywords:` directly to `<meta>` tags.
- Use revdate for "last updated" displays and feed timestamps.

### Layered attributes

Use a cascade, where later layers override earlier ones:

1. Site config
2. Per-directory defaults (an `_attributes.adoc` file in a folder)
3. Document header
4. CLI (`-a name=value`)

Respect AsciiDoc's own semantics, including unsetting with `!` and soft-setting with `@`. Because attribute references such as `{product-name}` and `{version}` resolve inside content, site-wide variables come for free with no shortcode syntax.

### Includes as a first-class build primitive

Support tagged regions (`tag::` / `end::`), line ranges, `leveloffset` and `indent`. Two big wins follow:

- **Literate docs**: include tagged regions straight from real source files, so code samples are never stale.
- **Precise incremental rebuilds**: the include graph shows exactly which pages to rebuild when a partial changes.

Sandbox includes to the site root by default, and keep remote includes off unless explicitly enabled.

### Native TOC and section machinery

- Honour `:toc:` placements (`left`, `right`, `preamble`, `macro`), `:toclevels:`, `:sectnums:`, `:sectanchors:` and `:sectlinks:`.
- Also expose the section tree to templates as structured data, so a layout can place the TOC in a sticky sidebar.
- Generated section IDs (`idprefix`, `idseparator`) give stable deep links across the site.

### Cross-document xrefs with build-time validation

- Resolve `xref:guide/install.adoc#prereqs[]` to the target's actual output URL.
- When link text is empty, fill it from the target section's title or reftext.
- Treat broken links as build errors. This is the feature Markdown SSGs most conspicuously lack.

### Conditionals as build profiles

`ifdef` / `ifndef` / `ifeval` combined with CLI attributes give you environments for free. For example, `--profile draft` sets `draft`, and content wrapped in `ifdef::draft[]` only appears in preview builds. The same mechanism handles product variants or editions from one source tree.

### Book doctype and chunking

- For `:doctype: book`, split by chapter or part into multiple pages with prev/next navigation, like Asciidoctor's multipage converter.
- Give `[preface]`, `[appendix]`, `[glossary]`, `[bibliography]` and `[colophon]` sections dedicated rendering.

This turns the SSG into a documentation and book publishing tool, not just a blog engine.

### Index terms become a site-wide index

Collect `((term))` and `(((primary, secondary)))` during indexing and render a generated A–Z index page linking to exact anchors. Almost no SSG offers this.

### Source blocks done properly

Highlight at build time (syntect with its pure-Rust regex backend keeps the binary free of C dependencies). Support:

- callouts (`<1>`) linked to callout lists
- `linenums`
- line highlighting (`highlight=`)
- `:source-highlighter:`

Pages then need no client-side JavaScript for code.

### STEM

Honour `:stem:` with latexmath and asciimath, rendering to MathML at build time. Browser support for MathML Core makes this viable without shipping KaTeX or MathJax.

### Semantic blocks and roles

Render admonitions, sidebars, examples, quotes and verse as semantic HTML. `[.role]` maps to CSS classes, so authors can style content without dropping into raw HTML.

### Data-driven tables

CSV and DSV tables, including CSV pulled in via `include::`, let authors build comparison pages or changelogs from data files.

### Macros as the extension system

Instead of inventing shortcodes, use AsciiDoc's own block and inline macro syntax:

- **Built-in site macros**, such as `pagelist::posts[limit=5,sort=revdate]`, `tags::[]` and `children::[]`.
- **Template-backed macros**: a block macro named `youtube::` maps to `templates/macros/youtube.html`, receiving its target and attributes.

Also support the standard `kbd:`, `btn:` and `menu:` UI macros, and docinfo files for per-page head and footer injection.

### Images and assets

Respect `imagesdir`, figure captions with auto-numbering, `link=` and sizing attributes. Copy, fingerprint and optionally generate responsive image variants in an asset stage.

---

## 4. Rendering Strategy

### Default: use acdc's HTML converter

acdc's Asciidoctor-compatible HTML is a good default, because existing Asciidoctor themes and CSS will mostly just work. Wrap it with:

- **AST transforms before conversion** (rewriting xref targets, injecting link text, rewriting image paths)
- **HTML post-processing after conversion** where needed

Layouts are rendered with MiniJinja (pure Rust, fast). Embed a default theme with `rust-embed`, so a bare `build` command works with zero files beyond content.

### Features that need no renderer changes

These only touch the parser and AST:

- header-as-metadata, the attribute cascade and `:page-*:` keys
- conditionals (resolved by the parser)
- include tracking for the dependency graph (parser hooks or include logging)
- the anchor registry and xref validation (index pass over the AST)
- index-term collection (AST pass)
- the sidebar TOC, built from the AST alongside the converter's in-page TOC
- feeds, sitemap, search index and taxonomies
- CSV tables, roles as classes, admonitions and docinfo, provided acdc renders them like Asciidoctor

### Features handled around the converter

These need intervention before or after conversion, but no converter changes:

| Feature | Approach |
|---|---|
| Body-only output for layouts | Use an embedded mode if acdc has one; otherwise strip the page wrapper in post-processing (and contribute embedded mode upstream) |
| Cross-document xref URLs (pretty URLs, base path, output paths that differ from source paths) | Rewrite xref targets in the AST, or rewrite `href`s afterwards |
| Empty xref text filled from another document's section title | Inject the text into the AST before conversion, since the converter only knows the current document |
| Asset fingerprinting and responsive images | Rewrite image targets in the AST, or `src` attributes afterwards |

### Features that need converter control

These need hooks into acdc's converter, a fork or a custom converter:

1. **Per-node template overrides**, letting themes restyle admonitions, listings and other blocks. This is inherently "intercept rendering of node type X".
2. **Custom site macros** such as `pagelist::posts[]` and template-backed `youtube::`. A workaround is to render them separately and splice them in as passthrough nodes before conversion, if the AST allows it.
3. **Index-term anchors.** For the generated index to deep-link to each term, the converter must emit an anchor at every `((term))` position. Asciidoctor's HTML backend drops index terms, so an Asciidoctor-compatible converter likely does too.
4. **Build-time highlighting with callouts.** Callout markers and `highlight=` line ranges interleave with highlighted code, which is much cleaner during rendering than afterwards.
5. **STEM as MathML.** Asciidoctor-style output wraps math in MathJax delimiters; converting at build time means owning that node's output (post-processing the delimiters is a fallback).
6. **Book chunking.** The converter must render a subtree (one chapter) rather than a whole document, with footnotes and xrefs resolving across the split pages.

### Path forward

1. Use acdc's HTML converter with AST transforms and post-processing through roadmap phases 1 to 3.
2. Before phase 4, contribute an extension point upstream: a per-node override callback that returns custom HTML or falls back to the default. This covers templates, macros, index anchors and highlighting without forking.
3. Only if that isn't accepted, fork or write a custom converter, using acdc's output as reference behaviour by diffing against it.

---

## 5. Static Binary and Developer Experience

- Target `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`.
- Use rustls everywhere and avoid C dependencies.
- Gate optional heavy features (remote includes, diagram rendering) behind Cargo features.
- **Dev server**: axum plus `notify`, with WebSocket live reload driven by the include graph.
- **Error reporting**: use miette and acdc's source positions to show errors at the exact file and line, traced through include chains.

---

## 6. Phased Roadmap

| Phase | Focus | Contents |
|---|---|---|
| 0 | Spike | Run a real-world AsciiDoc corpus through acdc, catalogue gaps, assess the HTML converter's extension hooks |
| 1 | Single-page MVP | Header-as-metadata, attribute cascade, acdc HTML conversion in layouts, default theme |
| 2 | Site model | Index pass, cross-document xrefs with validation, TOC and section nav, collections and taxonomies |
| 3 | Includes and speed | Include graph, incremental builds, dev server with live reload |
| 4 | Rich features | Converter extension point, highlighting with callouts, STEM, term index, book chunking, feeds, section-level search index with deep links |
| 5 | Extensibility | Template-backed macros, then optionally a sandboxed plugin layer (WASM or Rhai) for macros and post-processors that can't be expressed as templates |

The most distinctive pieces, the ones Markdown SSGs can't easily copy, are Phase 2's validated xref graph and Phase 4's term index and book chunking.
