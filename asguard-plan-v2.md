# AsciiDoc-Native Static Site Generator in Rust: High-Level Plan (v2)

> **What changed from v1.** v1's assumptions were checked against the acdc repository (parser 0.9.0). This version fixes those that were wrong and drops work acdc already does. It also replaces most of v1's "AST transforms plus HTML post-processing" approach with a single upstream converter change: **render hooks**. Section 1 summarises the findings, and section 4 describes the hooks. File and line references are to the acdc repository.

## Guiding Idea

Most static site generators treat markup as a black box that turns into an HTML string, then add site features on top. This project instead treats the **AsciiDoc document model as the site model**:

- Attributes become page and site metadata.
- The section tree becomes navigation.
- Anchors become a global, validated link graph.
- Macros become the extension system.

That is what makes AsciiDoc worth choosing over Markdown, and it is where the project should put its identity.

The integration with acdc follows the same idea: **the parser describes the document, and the SSG decides how site-level concerns render**. That split should hold through one narrow converter interface, not by rewriting acdc's AST or its HTML.

---

## 1. Foundations: acdc

[acdc](https://github.com/nlopes/acdc) is an AsciiDoc parser and converter written in Rust using a PEG grammar. It is a Cargo workspace. The pieces that matter here are:

- **`acdc-parser`** (published on crates.io): turns a string, reader or file into an AST that mirrors the draft AsciiDoc spec's ASG. A preprocessor stage handles includes, conditionals and attribute substitution.
- **`acdc-converters-core`**: shared `Visitor` trait, TOC, xref display resolution, and `TraversalContext` for attribute state at each body position.
- **`acdc-converters-html`**: an HTML5 converter of about 14,000 lines, checked against Asciidoctor, so it aims for Asciidoctor-compatible HTML.

### What acdc already provides

| Area | Status in acdc |
|---|---|
| Syntax coverage | The parser README lists broad support: tables with spans, CSV/DSV/PSV, AsciiDoc cells and nested tables, list continuation including ancestor continuation, footnotes, index terms, callouts, STEM, UI macros, tagged and line-range includes, `leveloffset`, `indent`, and `ifdef`/`ifndef`/`ifeval` |
| Body-only output | `RenderOptions { embedded: true }` follows Asciidoctor's embedded mode |
| Attribute precedence | `Options::builder().with_attributes(...)` sets values the document cannot override; `.with_defaults(...)` sets values it can. Soft-set (`@`) and unset (`!`) follow AsciiDoc semantics |
| Index pass data | `Document::references` (every xref target ID), `Document::toc_entries` and `Document::footnotes` are public fields |
| Source positions | `ParseResult::source_location(&Location)` maps any AST location to its file, through nested and partial includes. Warnings are structured and located |
| Highlighting | syntect with the pure-Rust `default-fancy` regex backend, behind the `highlighting` feature. Callouts inside highlighted code, `highlight=` line ranges, `linenums` and `:source-highlighter:` already work |
| TOC | `:toc:` placements `auto`, `left`, `right`, `preamble`, `macro`, plus `toclevels` |
| Docinfo | Docinfo files are supported (disabled in Secure mode) |
| Index catalog | With `:acdc-index:` and an `[index]` section, the HTML converter emits `<a id="_indexterm_N">` anchors and a per-document A–Z catalog. Asciidoctor's HTML converter does not do this |
| Front matter | A YAML front matter block is stripped and stored in the `front-matter` attribute, which helps when migrating Markdown-era sites |
| Safety | Safe modes `Unsafe`, `Safe`, `Server`, `Secure`. Remote includes need the `network` feature, a mode below `Secure`, and a caller-supplied `allow-uri-read` attribute. Fixed limits: tables are capped at 100 columns × 1,000 rows, remote responses at 10 MiB, include `indent=` at 4096, and include depth defaults to 64 |

### Constraints found in the code

**Parser**

1. **The include list is not public.** The preprocessor records included files internally, but no API returns them. Includes that produce no AST nodes (such as an attributes-only file) and missing `opts=optional` targets cannot be recovered from locations.
2. **The include sandbox and include resolution are tied together.** In Safe and Server modes the boundary is the entry document's directory. `with_base_dir()` moves the boundary, but it also changes where the entry document's relative includes resolve from. A page at `content/guide/page.adoc` cannot both resolve `include::foo.adoc[]` relative to `guide/` and reach `content/partials/`. Paths that escape are rewritten with a warning, not rejected. Symlinks are not resolved.
3. **Unknown block macros never reach the AST.** `pagelist::posts[limit=5]` and `youtube::abc123[]` parse as ordinary paragraph text.
4. **The AST is immutable after parsing.** `ParseResult::document()` returns `&Document<'_>` borrowed from an arena, with no mutable accessor. `Document` is not `Clone`, and several node types have crate-private fields. With render hooks, the SSG never needs to modify the AST, so this stops mattering.

**HTML converter**

5. **No extension hooks.** `HtmlVisitor`'s recursion calls its own methods, so a wrapper cannot intercept nested nodes.
6. **Cross-document xrefs are path-based.** `xref:guide/install.adoc#prereqs[]` becomes `href="guide/install.html#prereqs"`. When the link text is empty, it falls back to the path (`guide/install.html`).
7. **STEM is emitted as MathJax delimiters**, not MathML.
8. **Index-term anchors are counter-based and per-document.** `_indexterm_N` IDs shift when content changes, and the collected entries are crate-private.
9. **No multipage or chunked output.**

**Packaging and threading**

10. **Only the parser is published.** The converters are `publish = false`.
11. **Thread safety (unverified).** `ParseResult` can probably be moved between threads but not shared by reference (the arena is `Send` but not `Sync`). `Processor` uses `Rc`, so it is not `Send`; create one per thread.

### Upstream contributions

Constraints 5–9 share one root cause: the SSG cannot take part in rendering. Rather than one fix per symptom, the plan asks for **one converter interface** and **three small parser changes**:

| ID | Crate | Change | Unblocks |
|---|---|---|---|
| **P1** | parser | Public API returning resolved include paths, including missing optional targets | Include graph, incremental rebuilds |
| **P2** | parser | Separate include boundary from base directory (`with_include_root`, or similar) | Shared `partials/` under the default safe mode |
| **P3** | parser | Keep unknown block and inline macros as AST nodes (name, target, attributes, location) | Site macros |
| **H1** | html | `RenderHooks`: per-node overrides with default fallback, plus link, asset and index-anchor resolvers, and subtree rendering (section 4) | Xref URLs and text, asset paths, theme overrides, macro rendering, MathML, site-wide term index, book chunking |
| P4 | parser, core, html | Publish `acdc-converters-core` and `acdc-converters-html` | Stable dependency; not blocking |

Each parser change is small and self-contained. H1 is the one design discussion to hold with the acdc maintainers. It should be raised in phase 0.

**Why hooks, not a separate templated backend.** A standalone `html-templated` backend would either re-implement the HTML converter's Asciidoctor-compatibility logic in templates, which loses theme compatibility and drifts over time, or fall back to `HtmlVisitor` for nodes without a template. That fallback already needs `HtmlVisitor` to route its recursion through an override check, which *is* H1. Asciidoctor reached the same design: its `-T` template directory overrides individual nodes and falls back to the built-in converter. The template engine stays in the SSG, so acdc gains no templating dependency.

---

## 2. Architecture

A Cargo workspace with three main crates:

- **core**: site model, registry and build pipeline
- **render**: the `RenderHooks` implementation, MiniJinja templates and layouts
- **cli**: a thin command-line front end

### Build pipeline

1. **Discover**: walk the content tree. Files prefixed with `_` or in a `partials/` directory are include-only and never become pages.
2. **Parse**: parse in parallel with rayon, one `ParseResult` per page. Record each page's includes (P1).
3. **Index**: build a site-wide registry from each document's `references`, `toc_entries`, header attributes, index terms and site macro nodes (P3).
4. **Resolve**: validate cross-document xrefs against the registry and compute output URLs.
5. **Render**: convert each unmodified AST with an embedded-mode `Processor` created per thread. The SSG's `RenderHooks` (backed by the registry) supplies URLs, link text, asset paths, macro output and template overrides. Then apply layout templates.
6. **Emit**: write pages, plus feeds, sitemap, search index and the generated term index.

Separating indexing from rendering is the key decision. Every page can know about every other page's titles, anchors and attributes before any HTML is written. With hooks, step 5 reads the registry; it never modifies documents.

**Memory note.** The index pass keeps every `ParseResult` alive until rendering, so peak memory scales with the whole site. If that becomes a problem, extract an owned index (strings and IDs) in step 3, drop the ASTs, and re-parse in step 5. Parsing is fast, and the include graph keeps re-parsing cheap.

**Spike check.** Confirm with a compile-time assertion that `ParseResult: Send`. If it is not, parse and index on one thread, or extract owned index data per worker.

---

## 3. Taking Advantage of AsciiDoc Features

Each feature below names what it depends on: **acdc today**, **P1–P3**, or **H1**.

### Document header instead of YAML front matter — *acdc today*

The `= Title`, author line, revision line (version, date, remark) and `:attribute:` entries are the metadata, so no front matter is needed.

- Adopt an Antora-style `:page-*:` prefix for SSG-specific keys (`:page-layout:`, `:page-tags:`, `:page-draft:`). These are ordinary attributes; read them from `Document::attributes`, which holds the header snapshot.
- Map standard attributes like `:description:` and `:keywords:` directly to `<meta>` tags.
- Use revdate for "last updated" displays and feed timestamps. Set `SOURCE_DATE_EPOCH` for reproducible builds.
- For migrations, accept existing YAML front matter through acdc's `front-matter` attribute and parse it with serde.

### Layered attributes — *acdc today*

Use a cascade, where later layers override earlier ones:

1. Site config
2. Per-directory defaults (an `_attributes.adoc` file in a folder)
3. Document header
4. CLI (`-a name=value`)

Layers 1 and 2 go in `with_defaults` (the document can override them), and layer 4 goes in `with_attributes` (the document cannot). Per-directory defaults are parsed once per folder, and their header attributes are lifted into the defaults map rather than included textually, so this feature does not depend on P2.

AsciiDoc's own semantics, including unsetting with `!` and soft-setting with `@`, come with the parser. Because attribute references such as `{product-name}` and `{version}` resolve inside content, site-wide variables come for free with no shortcode syntax.

### Includes as a first-class build primitive — *acdc today, P1, P2*

acdc already supports tagged regions (`tag::` / `end::`, wildcards and negation), line ranges, `leveloffset` and `indent`. Two big wins follow:

- **Literate docs**: include tagged regions straight from real source files, so code samples are never stale.
- **Precise incremental rebuilds**: the include graph (P1) shows exactly which pages to rebuild when a partial changes. Until P1, any change to a partial rebuilds everything.

**Sandboxing.** Run in `Server` or `Safe` mode by default and keep remote includes off unless explicitly enabled. Until P2, set `with_base_dir(site_root)` and require entry-level includes to be written relative to the site root. Includes nested inside included files still resolve relative to the file that contains them. Document this difference from Asciidoctor for authors. Treat acdc's boundary warnings as build errors, because acdc rewrites escaping paths rather than rejecting them.

### Native TOC and section machinery — *acdc today*

- acdc already handles `:toc:` placements (`left`, `right`, `preamble`, `macro`), `:toclevels:`, `:sectnums:`, `:sectanchors:` and `:sectlinks:`.
- Also expose `Document::toc_entries` to templates as structured data, so a layout can place the TOC in a sticky sidebar. When the layout owns the TOC, unset `toc` for the converter to avoid rendering it twice.
- Generated section IDs (`idprefix`, `idseparator`) give stable deep links across the site.

### Cross-document xrefs with build-time validation — *acdc today (validation), H1 (rendering)*

- **Validation** needs nothing new: the index pass reads every xref node and checks it against the registry. Treat broken links as build errors, reporting file and line through `ParseResult::source_location`, even inside included content. This is the feature Markdown SSGs most conspicuously lack.
- **Rendering** goes through `resolve_xref`. The hook maps `guide/install.adoc#prereqs` to the target's real output URL (pretty URLs, base path, moved output) and, when the link text is empty, supplies the target's title or reftext from the registry.

### Conditionals as build profiles — *acdc today*

`ifdef` / `ifndef` / `ifeval` combined with CLI attributes give you environments for free, resolved by acdc's preprocessor. For example, `--profile draft` sets `draft`, and content wrapped in `ifdef::draft[]` only appears in preview builds. The same mechanism handles product variants or editions from one source tree.

### Book doctype and chunking — *H1*

- For `:doctype: book`, split by chapter or part into multiple pages with prev/next navigation, like Asciidoctor's multipage converter. The SSG calls H1's subtree rendering once per chapter, with the whole document's references and footnotes in scope. `resolve_xref` maps in-book anchors to the chapter page that holds them.
- Give `[preface]`, `[appendix]`, `[glossary]`, `[bibliography]` and `[colophon]` sections dedicated templates through block overrides.

This turns the SSG into a documentation and book publishing tool, not just a blog engine.

### Index terms become a site-wide index — *acdc today (collection), H1 (anchors)*

The parser models `((term))` and `(((primary, secondary, tertiary)))` as `IndexTerm` nodes, including `see` / `see-also` relationships. The `index_anchor` hook lets the SSG choose a stable anchor ID for each occurrence and record it. The generated A–Z index page then links to exact positions across the site. acdc's own per-document `:acdc-index:` catalog stays off. Almost no SSG offers this.

### Source blocks done properly — *acdc today*

Enable acdc's `highlighting` feature. It already highlights at build time with syntect's pure-Rust regex backend and supports:

- callouts (`<1>`) linked to callout lists
- `linenums`
- line highlighting (`highlight=`)
- `:source-highlighter:`

Pages then need no client-side JavaScript for code. The remaining work is theme CSS.

### STEM — *H1*

Honour `:stem:` with latexmath and asciimath, rendering to MathML at build time. Browser support for MathML Core makes this viable without shipping KaTeX or MathJax. An inline and block override for STEM nodes converts with a pure-Rust LaTeX and AsciiMath to MathML library. Until H1, ship MathJax using the config acdc already exports for embedded use.

### Semantic blocks and roles — *acdc today*

Render admonitions, sidebars, examples, quotes and verse as semantic HTML. `[.role]` maps to CSS classes, so authors can style content without dropping into raw HTML. acdc also has a semantic HTML variant (`HtmlVariant::Semantic`) worth evaluating for the default theme. Themes that want different markup use block overrides (H1).

### Data-driven tables — *acdc today*

acdc parses CSV, DSV and PSV tables, including CSV pulled in via `include::`, so authors can build comparison pages or changelogs from data files. Note the fixed limit of 100 columns × 1,000 rows.

### Macros as the extension system — *P3 + H1*

Instead of inventing shortcodes, use AsciiDoc's own block and inline macro syntax:

- **Built-in site macros**, such as `pagelist::posts[limit=5,sort=revdate]`, `tags::[]` and `children::[]`, implemented in Rust against the registry.
- **Template-backed macros**: a block macro named `youtube::` maps to `templates/macros/youtube.html`, receiving its target and attributes.

P3 makes macros visible as nodes. The index pass can then validate them (unknown macro names become build errors) and H1 renders them. Without P3 there is no reliable way to support this, so macros wait for phase 5 rather than relying on a text-matching workaround.

The standard `kbd:`, `btn:` and `menu:` UI macros and docinfo files for per-page head and footer injection already work in acdc.

### Images and assets — *acdc today, H1*

acdc already renders `imagesdir`, figure captions with auto-numbering, `link=` and sizing attributes. The asset stage copies, fingerprints and optionally generates responsive image variants. `resolve_asset` maps each image, video and audio target to its fingerprinted URL. Responsive `srcset` markup is an image block override.

---

## 4. Rendering Strategy: Render Hooks

acdc's Asciidoctor-compatible HTML stays the renderer, so existing Asciidoctor themes and CSS mostly just work. The SSG takes part in rendering through one interface on the HTML converter (H1), always in embedded mode. Layouts are rendered with MiniJinja (pure Rust, fast), and a default theme is embedded with `rust-embed`, so a bare `build` command works with zero files beyond content.

### The H1 proposal

```rust
pub trait RenderHooks {
    /// Return Some(html) to replace a node's output; None falls back to the default.
    fn render_block(&self, ctx: &mut HookContext<'_>, block: &Block<'_>) -> Option<Result<(), Error>> { None }
    fn render_inline(&self, ctx: &mut HookContext<'_>, node: &InlineNode<'_>) -> Option<Result<(), Error>> { None }

    /// Called for every inter-document xref. Returns the URL and, when the xref
    /// has no text, the text to display.
    fn resolve_xref(&self, target: &str, fragment: Option<&str>) -> Option<ResolvedLink> { None }

    /// Called for image, video and audio targets, and links to local files.
    fn resolve_asset(&self, target: &str) -> Option<String> { None }

    /// Called for each index-term occurrence; returns the anchor ID to emit.
    fn index_anchor(&self, term: &IndexTerm<'_>, section_id: Option<&str>) -> Option<String> { None }
}
```

The hooks are installed on the `Processor` (for example `Processor::with_hooks(Arc<dyn RenderHooks>)`).

`HookContext` gives an override what it needs to work with the default output instead of replacing all of it:

- `write(&str)`: append to the output.
- `render_default(node)`: render this node as acdc normally would. A template can wrap or decorate the default.
- `render_children(node)`: render child blocks or inlines with the default renderer, with hooks still applied.
- `attributes()`: the `TraversalContext` attributes at this position.
- `diagnostics()`: report located warnings through acdc's `Diagnostics`.

A companion `Processor::convert_subtree(&Document, &[Block], …)` renders a section with document-wide references, footnote numbering and caption counters in scope. Book chunking needs it.

**Design points to agree upstream**

- Every method has a default that returns `None`, so the trait can grow without breaking implementers.
- A hook that returns `None` costs one virtual call per node. Measure with acdc's `parser_bench`-style Criterion setup, and keep the converter fast when no hooks are installed.
- The template engine stays outside acdc. acdc only sees a trait.
- An `html-templated` CLI backend, or `-T templates/` like Asciidoctor, can come later as a thin acdc-cli front end over the same hooks.

### Template data model

AST nodes derive `Serialize`, so MiniJinja can receive them through serde directly. Some fields templates need are skipped in serialization, though (`CrossReference::text`, `xrefstyle` and `role`, for example). The SSG therefore gives templates:

- a small, stable view type per overridable node (kind, ID, roles, title, attributes, location), defined in the SSG and versioned with the theme API
- `content`: the default-rendered children, from `render_children`
- `default`: the default-rendered node, from `render_default`, so a template can wrap it

This keeps themes independent of acdc's internal AST changes.

### Before H1 lands (phases 1–2)

| Feature | Interim approach |
|---|---|
| Cross-document xref URLs and text | Post-process `href`s and replace bare-path link text in the HTML |
| Asset fingerprinting | Post-process `src` attributes |
| STEM | Ship MathJax |
| Theme overrides, site macros, term index, chunking | Not available; scheduled after H1 |

All interim code lives in one `postprocess` module in the render crate, so it can be deleted when H1 lands.

### If H1 isn't accepted

Maintain H1 as a small patch on a fork of `acdc-converters-html` and rebase it regularly. The patch is limited to dispatch points in `HtmlVisitor` plus the resolver call sites. That is much easier to carry than a re-implemented converter. Writing a full converter on the shared `Visitor` trait is the last resort, using acdc's output as reference behaviour by diffing against it.

---

## 5. Static Binary and Developer Experience

- Target `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`.
- Avoid C dependencies. acdc's parser and highlighting are pure Rust already. The optional `network` feature uses `ureq`; confirm it builds with rustls on musl.
- Gate optional heavy features (remote includes, diagram rendering) behind Cargo features, forwarding acdc's `network` and `highlighting` features.
- Depend on acdc's converter crates through a pinned git revision until P4 lands, and run a compatibility build in CI against acdc `main`.
- **Dev server**: axum plus `notify`, with WebSocket live reload driven by the include graph (P1). Until then, any change to a partial reloads everything.
- **Error reporting**: use miette with acdc's located `Warning`s and `ParseResult::source_location`, which already trace through include chains. Warnings from hooks go through the same `Diagnostics`. Treat `ParseResult::source_recovery()` (content acdc dropped or recovered) as a build error in strict builds.

---

## 6. Phased Roadmap

| Phase | Focus | Contents | Upstream |
|---|---|---|---|
| 0 | Spike | Run a real-world AsciiDoc corpus through acdc and compare with Asciidoctor; catalogue gaps; assert `ParseResult: Send`; prototype H1 on a branch with two hooks (`resolve_xref`, one block override) to measure overhead and settle the API | Open P1–P3 issues; propose H1 with the prototype |
| 1 | Single-page MVP | Header-as-metadata, attribute cascade, embedded HTML conversion in layouts, default theme, highlighting enabled, interim include sandbox | Contribute P1, P2 |
| 2 | Site model | Index pass, xref validation, URL and link-text rewriting (post-processing until H1), sidebar TOC and section nav, collections and taxonomies | Contribute H1 |
| 3 | Includes and speed | Include graph, incremental builds, dev server with live reload | Needs P1 |
| 4 | Rich features | Remove post-processing in favour of hooks, theme overrides and template data model, STEM as MathML, site-wide term index, book chunking, feeds, section-level search index with deep links | Needs H1 |
| 5 | Extensibility | Built-in and template-backed site macros, then optionally a sandboxed plugin layer (WASM or Rhai) for macros and post-processors that can't be expressed as templates | Needs P3, H1 |

The most distinctive pieces, the ones Markdown SSGs can't easily copy, are Phase 2's validated xref graph and Phase 4's term index and book chunking. Validation needs no upstream changes, so it is a good early demonstration. The term index and chunking both depend on H1, which makes the phase 0 prototype the most important early conversation with the acdc maintainers.
