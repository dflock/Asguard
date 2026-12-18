# Asguard: AsciiDoc-Native Static Site Generator in Rust, High-Level Plan (v3)

> **What changed from v2.** This plan has been rechecked against acdc at `acdc-parser` 0.11.0 and the unreleased changes after it.
>
> - The new custom include provider API (`IncludeSourceProvider`) lets the SSG record its own include graph and enforce its own include sandbox. P1 is dropped as an upstream request, and P2 becomes optional.
> - The library API now defaults to `SafeMode::Secure`, so the SSG must set the safe mode explicitly.
> - API changes from 0.10.0 are reflected, plus new include size limits and the renamed highlighting options.
> - Two v2 errors are corrected: front matter needs `skip-front-matter`, and UI macros need `experimental`.
> - Theme template overrides, carried over from v1 but implicit in v2, have their own subsection again in section 3, covering the file convention, lookup order and template variables.
> - The phase 0 spike no longer compares acdc's output with Asciidoctor. It checks content readiness, scale and theme compatibility instead (section 1).
> - The Guiding Idea adds "blocks and roles as semantic metadata" and two principles: content stays portable AsciiDoc, and the build is a validator.
> - Section 3 makes more use of standard AsciiDoc: richer header metadata (authors, revision, subtitle, keywords), page summaries, the `env-*` convention, `xrefstyle`/`reftext` across pages, a site-wide bibliography and glossary, titled blocks as indexable content, lifecycle roles, structured data, localisation through label attributes, docinfo, opt-in external link checking, and a consolidated validation table. The `youtube::` example is replaced, since `video::id[youtube]` is already standard AsciiDoc.
> - New optional upstream ask P5 (report undefined attribute references), and counters are listed as unsupported.
> - Rechecked against `acdc-parser` 0.11.0: the new adjustable total include budget, STEM notation and escaping changes, the documented fact that safe modes don't sanitise HTML (with a new opt-in passthrough policy), `toc2` deprecation warnings, and `--fail-on-warnings` naming for strict builds (since replaced by a single `--failure-level` setting).
> - Ideas adopted from Antora (3.2.1): built-in site and page attributes (`site-gen-asguard`, `page-edit-url` and others), optional `nav.adoc` navigation files with `navtitle`, unlisted-page warnings, `page-aliases` with generated redirects, a URL style setting, start and 404 pages, `robots.txt`, "Edit this page" links, `site.keys`, theme asset overlays, validated links to local files, a single `--failure-level` setting with JSON logs, and Antora-style lifecycle events for the plugin layer. P5 is raised to recommended, since Antora warns on undefined attributes by default.
> - Collections get permalink patterns (for example `/{year}/{month}/{day}/{slug}/` for a blog), driven by a new `page-pubdate` publication date. `revdate` keeps meaning "last updated", and collections sort by `page-pubdate`. A `page-draftdate` records when a page was first drafted, completing the lifecycle with `page-pubdate` and `revdate`. Page aliases also accept old URLs, and `asguard check --previous` compares against the last published sitemap to catch URLs that disappeared without a redirect.
>
> **Rechecked on 2026-12-04** against acdc `main` at `7921d373` (530 commits after the phase 0 spike's `7d533021`). See `spike/RESULTS.md` section 7.
>
> - Highlighting moved from syntect to giallo, which loads its grammars once per process, so the syntect caching fix is no longer needed. Rendering the 14,000-page corpus with highlighting takes 1.44 s.
> - Upstream PR #504 adds an extensions mechanism: registered macros, tree processors, reference normalizers and native block renderers. It covers most of P3 and part of H1, so both are now pursued as feedback on #504 rather than as separate proposals.
> - `relfileprefix` and `relfilesuffix` now work for file xrefs, so folder-style URLs no longer need a hook.
> - The HTML converter can now read image files (`data-uri`, inline SVG) outside the include provider. This is a new sandboxing concern (P8).
> - The parser API moved to typed reads (`DocumentRef`, `*Ref` handles), and the HTML `Processor` is now `Converter`.
>
> The required upstream work is still render hooks (H1) and site macros (P3), now through PR #504. File and line references are to the acdc repository.
>
> **Rechecked again later on 2026-12-04** against `main` at `cab87f88f` (23 more commits) and the rebased #504 at `ee1462c94`. See `spike/RESULTS.md` section 8. Nothing in the plan's upstream needs changed, and performance is the same.
>
> - `sectanchors` (#536) and `:dark-mode: auto` with light/dark `highlight-style` pairs (#540) are merged. `sectlinks` is still unsupported (this plan wrongly listed both as already supported).
> - Discrete headings are now reference targets with generated IDs, so the site index must record them.
> - `SectionRef::effective_id()` and identity hashing of section handles help the index pass.
> - #504 is still open (rebased again on 2026-12-05 as `e8e6a94f0`, with no API change). All five gaps in the feedback draft remain. The `list-of::` example extension (on a separate branch) is a model for Asguard's lists of figures and `pagelist::`.

## Guiding Idea

Most static site generators treat markup as a black box that turns into an HTML string, then add site features on top. This project instead treats the **AsciiDoc document model as the site model**:

- Attributes become page and site metadata.
- The section tree becomes navigation.
- Anchors become a global, validated link graph.
- Macros become the extension system.
- Blocks and roles become semantic metadata. A titled figure, an `[abstract]`, a `[qanda]` list or a `[.deprecated]` section says what the content *is*, and the registry indexes it the way it indexes pages.

That is what makes AsciiDoc worth choosing over Markdown, and it is where the project should put its identity.

Two principles follow from it:

- **Content stays portable AsciiDoc.** A page should still render acceptably in Asciidoctor, on GitHub and in editor previews. The SSG adds meaning through standard attributes, roles, conditionals and macros, never through new markup. Site-only features sit behind `ifdef::env-site[]`, and standard AsciiDoc mechanisms (`video::`, docinfo, `:keywords:`, `[abstract]`, label attributes) are preferred over SSG-specific equivalents. This is the clearest difference from shortcode-based SSGs, and it rules out features that would lock content in.
- **The build is a validator.** Links, citations, glossary references, includes, macros and attribute references are all checked before anything is published, and every problem is reported at file and line. Xref validation is the headline example, but it is a property of the whole design, not one feature.

The integration with acdc follows the same idea: **the parser describes the document, and the SSG decides how site-level concerns are handled**. acdc already provides one narrow interface for this on the input side (include providers). The plan asks for the matching interface on the output side (render hooks), rather than rewriting acdc's AST or its HTML.

---

## 1. Foundations: acdc

[acdc](https://github.com/nlopes/acdc) is an AsciiDoc parser and converter written in Rust using a PEG grammar. It is a Cargo workspace. The pieces that matter here are:

- **`acdc-parser`** (0.11.0 on crates.io, minimum Rust 1.88): turns a string, reader or file into an AST that mirrors the draft AsciiDoc spec's ASG. A preprocessor stage handles includes, conditionals and attribute substitution.
- **`acdc-converters-core`**: shared `BlockVisitor` and `DocumentVisitor` traits, TOC, xref display resolution, and `TraversalContext` for attribute state at each body position.
- **`acdc-converters-html`**: an HTML5 converter of about 14,000 lines, checked against Asciidoctor, so it aims for Asciidoctor-compatible HTML.

### What acdc already provides

| Area | Status in acdc |
|---|---|
| Syntax coverage | Tables with spans, CSV/DSV/PSV, AsciiDoc cells and nested tables; list continuation including ancestor continuation; footnotes, index terms with `see`/`see also`, callouts, STEM; tagged and line-range includes, `leveloffset` and `indent`; and `ifdef`/`ifndef`/`ifeval` |
| Body-only output | `RenderOptions { embedded: true }` follows Asciidoctor's embedded mode |
| Attribute precedence | `Options::builder().with_attributes(...)` sets values the document cannot override; `.with_defaults(...)` sets values it can. `build()` returns `Result`. Soft-set (`@`) and unset (`!`) follow AsciiDoc semantics. `DocumentAttributes` is read-only, with `get()` returning a value that has `as_str()`, `as_integer()`, `is_presence()` and `text()` |
| Index pass data | Typed reads on `ParseResult::document()`: `references()` (a catalog of sections, blocks, inline anchors and bibliography entries), `toc_entries()` and `footnotes()`, plus `SectionRef::effective_id()` and `DiscreteHeadingRef::effective_id()` (section handles compare and hash by node identity), plus `descendants()` for a structural walk and `ParseResult::conditionals()`. Nodes are read through `*Ref` handles, matched with `BlockKind` and `InlineKind` |
| Include loading | `OptionsBuilder::with_include_loader(IncludeLoader::custom(provider))` gives every include read to a caller-supplied `IncludeSourceProvider`, with the target already resolved and checked against the safe mode. `IncludeLoader::Disabled` turns include reading off |
| Source positions | `ParseResult::source_location(&Location)` maps any AST location to its file, through nested and partial includes. `Position` carries its include chain. Warnings are structured and located, and `source_recovery()` reports content that was dropped or recovered |
| Highlighting | giallo (pure Rust), behind the `highlighting` feature, with one shared registry per process. Callouts inside highlighted code, `highlight=` line ranges and `linenums` work. Any `source-highlighter` value turns it on; only an unset attribute turns it off. Configure it with `:highlight-css:` and `:highlight-style:` (giallo theme names, or a light/dark pair such as `github-light,github-dark`; the default is `github-light`, `github-dark` with `:dark-mode:`, or the pair with `:dark-mode: auto`, which follows the reader's colour scheme). Blocks with a line over 16 KiB are not highlighted, with a warning |
| TOC | `:toc:` placements `auto`, `left`, `right`, `preamble`, `macro`, plus `toclevels` |
| Docinfo | Docinfo files are supported below Secure mode |
| Index catalog | With `:acdc-index:` and an `[index]` section, the HTML converter emits `<a id="_indexterm_N">` anchors and a per-document A–Z catalog. Asciidoctor's HTML converter does not do this |
| Front matter | With the `skip-front-matter` attribute set, a YAML front matter block is stripped and stored in the `front-matter` attribute |
| UI macros | `kbd:`, `btn:` and `menu:` work when the `experimental` attribute is set |
| Reproducibility | `SOURCE_DATE_EPOCH` gives deterministic UTC timestamps |
| STEM | `stem:[]`, `latexmath:[]`, `asciimath:[]` and stem blocks. The notation defaults to AsciiMath when `:stem:` is absent, empty or unknown; `latex` and `tex` select LaTeX; `[latexmath]`/`[asciimath]` blocks and positional notation override the document value. HTML output escapes `<`, `>` and `&` and wraps formulas in MathJax delimiters |
| Safety | Safe modes `Unsafe`, `Safe`, `Server`, `Secure`. **The library parser and converters default to `Secure`**, which turns includes into links, never calls a provider, and disables docinfo; only the CLI defaults to `Unsafe`. Remote includes need a mode below `Secure`, a caller-supplied `allow-uri-read`, and either the `network` feature or a custom provider. **Safe modes do not sanitise HTML output**: passthrough blocks and `pass:[]` emit raw HTML in every mode, matching Asciidoctor. The HTML converter reads image files for `:data-uri:` and SVG `opts=inline` without going through the include provider (see section 3). Limits are listed below |

**Limits** (all differ from Asciidoctor; only the total include budget can be changed):

- Each include can select at most 10 MiB of normalized text, measured before and after `indent=`. Larger selections fail with `Error::IncludeSourceTooLarge`, and overly complex tag selections fail with `Error::IncludeSelectionTooComplex`. Use `lines=` or `tag=` to select part of a larger source. Finite `lines=` selections stop reading early.
- All includes in one parse share a **total budget of 64 MiB** by default. Each include counts its selected text after `indent=`, so a partial included five times counts five times; the entry document doesn't count. Exceeding it fails with `Error::IncludeExpansionTooLarge` at the include directive. The caller can change it with `OptionsBuilder::with_max_total_include_bytes()`; documents cannot.
- Remote responses are limited to 10 MiB after decompression.
- Include `indent=` is capped at 4096.
- Tables are capped at 100 columns × 1,000 rows.
- Include depth defaults to 64 (`max-include-depth`).

### Constraints found in the code

**Parser**

1. **Built-in include confinement ties together resolution and the boundary.** In Safe and Server modes, the effective base directory both resolves entry-level includes and acts as the boundary. Escaping paths are rewritten with a warning rather than rejected, and symlinks are not resolved. *Section 3 shows how a custom provider solves this in the SSG.*
2. **Unknown block macros never reach the AST.** `pagelist::posts[limit=5]` and `related::[]` parse as ordinary paragraph text. PR #504 adds registered block and inline macros; unregistered names still become text.
3. **The AST is immutable after parsing.** `ParseResult::document()` returns `&Document<'_>` borrowed from an arena, with no mutable accessor. With render hooks the SSG never needs to modify the AST, so this stops mattering. PR #504 adds tree processors that make checked edits during parsing, if that is ever needed.
4. **Index terms hold inline nodes, not strings**, and `inlines_to_string()` was removed. The SSG needs its own inline-to-text function for index labels, search text, summaries and `<title>` values.
5. **Undefined attribute references are not reported.** acdc defaults `attribute-missing` to `skip` and emits no warning, so a misspelt `{product-nmae}` silently stays in the output. Asciidoctor's `attribute-missing=warn` is not available.
6. **Counters are not supported.** `{counter:name}` and `{counter2:name}` are removed with a warning.
7. ~~`relfileprefix` is not supported~~ **Fixed upstream:** `relfileprefix` and `relfilesuffix` now apply to file xrefs, so `relfileprefix=/` with `relfilesuffix=/` gives folder-style URLs. Link text still falls back to the path.

**HTML converter**

8. **No extension hooks on `main`.** The concrete visitors are now crate-private, so a wrapper cannot intercept nested nodes. PR #504 adds native block renderers, but HTML only offers paragraphs, listings and literal blocks to them.
9. **Cross-document xrefs are path-based.** `xref:guide/install.adoc#prereqs[]` becomes `href="guide/install.html#prereqs"`. When the link text is empty, it falls back to the path.
10. **STEM is emitted as MathJax delimiters**, not MathML.
11. **Index-term anchors are counter-based and per-document.** `_indexterm_N` IDs shift when content changes, and the collected entries are crate-private.
12. **No multipage or chunked output.**

**Packaging and threading**

13. **Only the parser is published.** `acdc-converters-core` and `acdc-converters-html` are `publish = false`.
14. **Thread safety.** Include providers must be `Send + Sync`. `ParseResult` is `Send` (confirmed by the phase 0 spike, on `7d533021`, `7921d373` and `cab87f88f`). The HTML `Converter` (formerly `Processor`) uses `Rc`, so it is not `Send`; create one per thread.
15. **Upstream release binaries target glibc.** acdc-cli's Linux release builds need glibc 2.28 or later. The SSG's musl targets are not tested upstream.

### Upstream contributions

| ID | Crate | Change | Status | Unblocks |
|---|---|---|---|---|
| **P3** | parser | Site macros with name, target, attributes and location | **Mostly covered by PR #504** (registered macros). Remaining: warn on unregistered macro names, and links in macro output | Site macros |
| **H1** | html | Per-node overrides with default fallback, plus link, asset and index-anchor resolvers, and subtree rendering (section 4) | **Partly covered by PR #504** (block renderers for paragraphs, listings and literal blocks; reference normalizers). Remaining: all block kinds, conversion-time link text, unresolved local IDs, asset and index-anchor resolvers, subtree rendering | Xref text, asset paths, theme overrides, macro rendering, MathML, site-wide term index, book chunking |
| P2 | parser | Separate the built-in include boundary from the base directory, and resolve symlinks | Optional | Lets the SSG use built-in Safe/Server confinement instead of its own provider |
| P4 | core, html | Publish `acdc-converters-core` and `acdc-converters-html` | Optional | Stable dependency |
| P5 | parser | Report undefined attribute references as located warnings, honouring `attribute-missing=warn` | **Recommended** | Undefined-attribute validation without an SSG lint pass. Antora sets `attribute-missing=warn` by default, so AsciiDoc site authors expect this |
| P6 | parser | Conceal `docdir`, `docfile` and `user-home` independently of safe mode | Optional | Lets the SSG stop pages from publishing local paths without a post-build check |
| P7 | parser | Keep the `IncludeSourceProvider` error message in include warnings | Optional | Authors see why the sandbox refused an include |
| P8 | html | Route `data-uri` and inline SVG image reads through a caller-supplied reader, or confine them to a configurable root | **Recommended** | Image reads inside the site sandbox, and image dependencies in the include graph |
| P9 | html | Document (or change) which `source-highlighter` values turn highlighting on | Optional | Clarity; the SSG unsets the attribute to turn highlighting off |
| ~~P1~~ | parser | ~~Public include list~~ | **Not needed** | Done in the SSG with a recording include provider |
| ~~syntect caching~~ | html | ~~Share syntect's syntax and theme sets~~ | **Not needed** | Upstream switched to giallo, which shares its registry |

H1 is the one design discussion to hold with the acdc maintainers. It now happens on PR #504, together with what remains of P3. Drafts for all of these are in `upstream-issues/`.

### Phase 0 checks

The spike does **not** compare acdc's output with Asciidoctor across a corpus. That is acdc's own job, done through its fixture tests, TCK adapter and Asciidoctor comparison workflow. A difference found that way is either an acdc bug or a documented deliberate difference. Either way the fix belongs upstream, and the SSG's architecture does not depend on how many there are.

The spike checks only what affects this project:

1. **Content readiness.** Parse the content the SSG is meant to publish, and triage anything reported by `ParseResult::source_recovery()` or the warnings. Blockers are filed as acdc issues; they are not SSG work.
2. **Scale.** Measure time and peak memory for parsing every page in parallel while keeping all ASTs for the index pass. The result decides whether the drop-and-re-parse approach in section 2's memory note is needed from the start.
3. **Theme compatibility.** The default rendering path assumes existing Asciidoctor themes mostly just work, which depends on acdc's HTML structure and CSS classes matching Asciidoctor's. Spot-check the blocks the default theme styles while building it.

**Why hooks, not a separate templated backend.** A standalone `html-templated` backend would either re-implement the HTML converter's Asciidoctor-compatibility logic in templates, which loses theme compatibility and drifts over time, or fall back to `HtmlVisitor` for nodes without a template. That fallback already needs `HtmlVisitor` to route its recursion through an override check, which *is* H1. Asciidoctor reached the same design: its `-T` template directory overrides individual nodes and falls back to the built-in converter. H1 is also the output-side counterpart of the include provider acdc already has: a trait the caller implements, with acdc keeping ownership of the defaults.

---

## 2. Architecture

A Cargo workspace with three main crates:

- **core**: site model, registry, include provider and build pipeline
- **render**: the `RenderHooks` implementation, MiniJinja templates and layouts
- **cli**: a thin command-line front end

### Build pipeline

1. **Discover**: walk the content tree. Files prefixed with `_` or in a `partials/` directory are include-only and never become pages.
2. **Parse**: parse in parallel with rayon, one `ParseResult` per page. Each parse uses the site include provider (section 3), which records that page's includes and enforces the sandbox.
3. **Index**: build a site-wide registry from each document's `references`, `toc_entries`, header attributes (authors, revision, keywords, language, translation key, `navtitle`, `page-aliases`), summaries, index terms, bibliography entries, glossary terms, titled blocks with captions, lifecycle markers, external URLs and site macro nodes (P3). Store each page's include set in the include graph. Parse any `nav.adoc` navigation files into the navigation tree.
4. **Resolve**: compute output URLs from the URL style and any collection permalink pattern, register page aliases, and validate cross-document xrefs, navigation entries and local file links against the registry.
5. **Render**: convert each unmodified AST with an embedded-mode HTML `Converter` created per thread. The SSG's `RenderHooks` (backed by the registry) supplies URLs, link text, asset paths, macro output and template overrides. Then apply layout templates.
6. **Emit**: write pages, plus feeds, the search index, the generated term index, redirects for page aliases and the start page, a 404 page, and (when the site URL is set) the sitemap and `robots.txt`.

Separating indexing from rendering is the key decision. Every page can know about every other page's titles, anchors and attributes before any HTML is written. With hooks, step 5 reads the registry; it never modifies documents.

### Parser and converter configuration

Every parse and conversion uses explicit settings, because the library defaults (Secure mode, which disables includes and docinfo) are wrong for an SSG:

| Setting | Value | Why |
|---|---|---|
| Parser safe mode | `Unsafe`, with the site include provider | The provider enforces the sandbox (section 3). Without the provider, use `Safe` or `Server` |
| Converter safe mode | Same as the parser | Library converter options also default to `Secure`, which disables docinfo. In `Unsafe` mode, SVG `opts=inline` reads files from anywhere; `Safe` confines them to the page's directory (see section 3) |
| `with_attributes` | `env=site`, `env-site`, `site-gen=asguard`, `site-gen-asguard`, `site-title`, `site-url`, the per-page built-in attributes (see "Built-in site and page attributes" in section 3), `experimental`, `skip-front-matter` (when migrating), `data-uri!` (unless the site enables embedding), CLI `-a` values, profile attributes | Values the document cannot override |
| `with_defaults` | Site config, language label attributes, per-directory `_attributes.adoc`, `highlight-css`, `highlight-style`, `source-highlighter`, `docinfo`, `docinfodir` | Values the document can override |
| `allow-uri-read` | Only when remote includes are enabled in the site config | A document cannot grant itself this permission |
| Compatibility mode | `CompatibilityMode::Asciidoctor`, set explicitly | It is the default, but pinning it keeps parsing stable if upstream changes the default |
| `with_max_total_include_bytes` | From `site.toml`, defaulting to acdc's 64 MiB | Pages built from many large or repeated includes can need more; documents cannot raise it |
| Environment | `SOURCE_DATE_EPOCH` in reproducible builds | Deterministic timestamps |

**Memory note.** The index pass keeps every `ParseResult` alive until rendering, so peak memory scales with the whole site. The phase 0 scale check measures this. If it becomes a problem, extract an owned index (strings and IDs) in step 3, drop the ASTs, and re-parse in step 5. Parsing is fast, and the include graph keeps re-parsing cheap.

**Spike check.** Confirm with a compile-time assertion that `ParseResult: Send`. If it is not, parse and index on one thread, or extract owned index data per worker.

---

## 3. Taking Advantage of AsciiDoc Features

Each feature below names what it depends on: **acdc today**, **SSG only**, **P3**, **P5** or **H1**. "acdc today" means acdc already parses (and usually renders) the feature; the SSG may still need an index pass or a template to use it site-wide.

### Document header instead of YAML front matter — *acdc today*

The `= Title`, author line, revision line (version, date, remark) and `:attribute:` entries are the metadata, so no front matter is needed.

- **Page keys.** Adopt an Antora-style `:page-*:` prefix for SSG-specific keys (`:page-layout:`, `:page-tags:`, `:page-draft:`). These are ordinary attributes; read them from `Document::attributes`, which holds the values at the end of the header. Values set later in the body are separate `Block::DocumentAttribute` events, so page metadata belongs in the header.
- **Standard keys first.** Map `:description:` and `:keywords:` directly to `<meta>` tags. Use `:keywords:` as the fallback for `:page-tags:`, so plain AsciiDoc files get tags without any SSG-specific attribute.
- **Title and subtitle.** A doctitle with a subtitle (`= Main Title: Subtitle`) maps to the page title and subtitle, the `<title>` element and the Open Graph title.
- **Authors.** The author line can hold several authors (`Ada Lovelace <ada@example.org>; Charles Babbage`). Each becomes a byline entry, an author taxonomy page and a feed `<author>`. Per-site author profiles (bio, avatar) live in site config, keyed by the author's name or email.
- **Lifecycle dates.** Three dates track a page from start to latest edit:

  | Stage | Attribute | Used for |
  |---|---|---|
  | Drafted | `:page-draftdate:` | Metadata only: templates can show it ("drafted 2019, published 2023"), and it becomes `dateCreated` in structured data |
  | Published | `:page-pubdate:` | Dated permalinks, collection order, feed `<published>` and `datePublished` (see "Collections and permalinks") |
  | Last revised | `revdate` (standard AsciiDoc, from the revision line) | "Last updated" displays, feed `<updated>` and `dateModified` |

  AsciiDoc has no standard attributes for the first two, and `revdate` can't serve as the publication date without a typo fix changing a post's URL. There is deliberately no `page-revdate`: `revdate` is already standard and shown by Asciidoctor, GitHub and editors. All three accept a date or a date and time, and are optional unless a dated permalink needs `page-pubdate`. Dates that are out of order (a draft date after the publication date, or a publication date after `revdate`) produce a warning.
- **Revision line.** `revdate` drives "last updated" displays and feed `<updated>` timestamps. `revnumber` labels versioned documentation. `revremark` becomes a short "what changed" note shown on the page and in feed entries. Set `SOURCE_DATE_EPOCH` for reproducible builds.
- **Migrations.** Set `skip-front-matter` so acdc strips YAML front matter and stores it in the `front-matter` attribute. Parse it with serde. Content imported from older Asciidoctor sites may set the deprecated `toc2` attribute, which acdc now reports with a deprecation warning; replace it with `:toc: left`.

### Page summaries — *acdc today*

Listings, feeds, search results and `<meta name="description">` all need a short summary. AsciiDoc already has places for one, used in this order:

1. `:description:` in the header
2. an `[abstract]` block
3. the preamble (content before the first section), truncated at a block boundary

Authors who want a different listing excerpt from the meta description write an `[abstract]`. The SSG renders summaries through the normal pipeline, so formatting and links inside them still work, and strips them to plain text where HTML isn't allowed.

### Layered attributes — *acdc today*

Use a cascade, where later layers override earlier ones:

1. Site config
2. Language defaults (see "Localisation")
3. Per-directory defaults (an `_attributes.adoc` file in a folder)
4. Document header
5. CLI (`-a name=value`)

Layers 1 to 3 go in `with_defaults` (the document can override them), and layer 5 goes in `with_attributes` (the document cannot). Per-directory defaults are parsed once per folder, and their header attributes are lifted into the defaults map rather than included textually. Because `DocumentAttributes` is read-only, the SSG keeps its own ordered map of `(name, value)` pairs per layer and passes iterators to the builder.

AsciiDoc's own semantics, including unsetting with `!` and soft-setting with `@`, come with the parser. Because attribute references such as `{product-name}` and `{version}` resolve inside content, site-wide variables come for free with no shortcode syntax. A `url-*` naming convention (`:url-repo:`, `:url-issues:`) gives the site one place to change external URLs.

### Includes as a first-class build primitive — *acdc today + SSG only*

acdc already supports tagged regions (`tag::` / `end::`, wildcards and negation), line ranges, `leveloffset` and `indent`. Two big wins follow:

- **Literate docs**: include tagged regions straight from real source files, so code samples are never stale. Keep each selection under the 10 MiB per-include limit, using `tag=` or `lines=` on large generated files, and each page under the total include budget (64 MiB by default, configurable in `site.toml`). Repeated includes of the same partial each count toward the budget.
- **Precise incremental rebuilds**: the include graph shows exactly which pages to rebuild when a partial changes.

**The site include provider.** One `IncludeSourceProvider` implementation does three jobs:

```rust
struct SiteIncludes {
    site_root: PathBuf,              // canonicalized
    remote: Option<RemotePolicy>,    // None unless the site enables remote includes
    seen: Mutex<Vec<IncludeRecord>>, // one provider instance per page parse
}

impl IncludeSourceProvider for SiteIncludes {
    fn open(&self, target: &IncludeSourceTarget) -> Result<IncludeSource, IncludeSourceError> {
        // 1. Record: push the resolved target, found or not, into `seen`.
        // 2. Sandbox: canonicalize the path (resolving symlinks); refuse
        //    anything outside `site_root` with `IncludeSourceErrorKind::Unavailable`
        //    (a located warning, which the build treats as an error).
        // 3. Load: read from disk, or from the dev server's in-memory overlay.
    }
}
```

- **Recording** catches includes that produce no AST nodes (such as attributes-only files) and missing `opts=optional` targets, because the provider is called and returns `NotFound`. Adding such a file later then correctly triggers a rebuild. Includes inside inactive conditionals and outside a `lines=` selection are not read, which is correct for dependency tracking.
- **Sandboxing.** The parser runs in `Unsafe` mode, so it resolves each include relative to the file that contains it, as Asciidoctor does. The provider enforces the site root with symlinks resolved. That is stricter than the built-in Safe/Server confinement, and authors can write ordinary relative includes such as `include::../partials/note.adoc[]`.
- **Loading** from an overlay lets the dev server parse unsaved or generated content without writing it to disk.
- **Remote includes** stay off unless the site config enables them. The policy then checks an allowlist of hosts and the caller sets `allow-uri-read`. A custom provider can fetch them with the SSG's own HTTP client instead of acdc's `network` feature.

**Fallback.** If the provider approach turns out unsuitable, run in `Safe` mode with `with_base_dir(site_root)`. Entry-level includes then resolve from the site root, so authors must write them root-relative, and symlinks are not checked. Upstream P2 would remove that trade-off.

**Things to confirm in phase 0:**

- Docinfo files are not read through the include provider. *Checked (`spike/RESULTS.md` section 5):* on `main`, the HTML converter also reads image files for `:data-uri:` and SVG `opts=inline`, outside the provider. Lock `data-uri!`, and treat inline SVG as an open risk until P8 or converter `Safe` mode is settled.
- Whether `Fatal` or `Unavailable` gives the better build-error behaviour for sandbox violations.

### Conditionals as build profiles — *acdc today*

`ifdef` / `ifndef` / `ifeval` combined with caller attributes give you environments for free, resolved by acdc's preprocessor. For example, `--profile draft` sets `draft`, and content wrapped in `ifdef::draft[]` only appears in preview builds. The same mechanism handles product variants or editions from one source tree. Pages are rebuilt when the profile changes, because profile attributes are part of every page's build key.

**The `env-*` convention.** The SSG always sets `env=site` and `env-site`, the same attributes Antora sets, alongside GitHub's `env-github`. Content already written for Antora's site environment therefore works unchanged. `site-gen-asguard` is also set, for the rare content that must target Asguard specifically (Antora sets `site-gen-antora`). Authors can then write content that adapts to where it is read:

```asciidoc
ifdef::env-site[]
pagelist::guides[limit=5]
endif::[]
ifndef::env-site[]
See the link:guides/[guides folder].
endif::[]
```

This is what keeps content portable (see the Guiding Idea): site-only features sit behind `env-site`, and the same file still reads well on GitHub or in an editor preview.

### Built-in site and page attributes — *SSG only*

Like Antora's intrinsic attributes, the SSG passes information about the site and the current page into every parse, so content, conditionals and templates can use it. They are read-only (set through `with_attributes`):

| Attribute | Value |
|---|---|
| `env`, `env-site` | `site`, set, as in Antora |
| `site-gen`, `site-gen-asguard` | `asguard`, set |
| `site-title`, `site-url` | From `site.toml` |
| `page-relative-src-path` | The page's path relative to the content root |
| `page-url` | The page's published URL |
| `page-edit-url` | The "Edit this page" URL, when configured |
| `page-origin-url`, `page-origin-refname` | The repository URL and branch, when the site is a git checkout |

The SSG never lets a document override them. Custom page attributes keep the `page-` prefix in the source and appear to templates without it (`:page-layout:` becomes `page.attributes.layout`), as in Antora's template model.

### Native TOC and section machinery — *acdc today*

- acdc handles `:toc:` placements (`left`, `right`, `preamble`, `macro`), `:toclevels:`, `:sectnums:` and, since `cab87f88f`, `:sectanchors:` (an empty `<a class="anchor">` self-link; `sectanchors=after` puts it after the title). `:sectlinks:` is not supported: a theme that wants clickable headings needs H1 or post-processing.
- Expose `Document::toc_entries` to templates as structured data, so a layout can place the TOC in a sticky sidebar. `TocEntry::kind` identifies special sections (appendix, glossary and so on), and `TocEntry::number()` gives the assigned number. When the layout owns the TOC, unset `toc` for the converter to avoid rendering it twice.
- Generated section IDs (`idprefix`, `idseparator`) give stable deep links across the site. Repeated headings get unique IDs. `== Title [[id]]` sets an explicit ID, as in Asciidoctor. With `sectids` unset, headings without an explicit ID have none, so the index pass must not invent one.
- Discrete headings (`[discrete]`) are excluded from navigation, which gives authors a standard way to add headings that don't appear in the sidebar. They are still reference targets: they get generated IDs and resolve by title, so the index pass records them for cross-page xrefs.

### Navigation files — *acdc today + SSG only*

By default the site navigation follows the folder tree, ordered by `:page-nav-order:` and then title. A folder can instead define its navigation explicitly in a `nav.adoc`, following Antora's format: an ordinary AsciiDoc unordered list (up to five levels) of xrefs, external links and plain text, with optional list titles:

```asciidoc
.Getting started
* xref:index.adoc[]
** xref:install.adoc[]
** xref:install.adoc#prereqs[Prerequisites]
* https://github.com/example/widget[Source code]
```

- Every xref in a navigation file is validated like any other.
- An xref with empty link text uses the target page's `navtitle`, falling back to `reftext` and then the page title (Antora's fallback chain). `:navtitle:` lets a long page title have a short sidebar entry. Unlike Antora, an xref to a section (`#prereqs`) with empty text uses that section's title rather than requiring explicit text.
- Navigation files can include partials, so large menus can be split up.
- **Unlisted pages.** When a folder has a `nav.adoc`, any page in it that the navigation doesn't reach produces a warning. `:page-unlisted:` marks a page as deliberately unlisted (still published and linkable, but not in the menu).
- Breadcrumbs and previous/next links follow the navigation tree.

### URLs, redirects and page aliases — *SSG only*

**URL style.** `site.toml` chooses how page URLs end, with Antora's three styles: `indexify` (default; `guide/install/`), `html` (`guide/install.html`) or `drop` (`guide/install`, which needs web server support). `index.adoc` maps to its folder's URL in every style.

**Page aliases.** When a page is renamed or moved, it claims its old path with `:page-aliases:` (a comma-separated list of source paths; an entry starting with `/` is an old URL instead, see "Collections and permalinks"):

```asciidoc
= Installing the CLI
:page-aliases: setup.adoc, guide/getting-started.adoc
```

- The SSG generates a redirect from each old URL to the page's current URL.
- An xref to an old path still resolves to the new page, so a rename never breaks links inside the site or links into it from elsewhere.
- Two pages claiming the same alias, or an alias that collides with an existing page, is a build error.

**Redirect output.** Redirects use the format the host understands, chosen with `redirect_facility`: `static` (default; a meta-refresh HTML page at the old URL), `netlify`, `gitlab` (both `_redirects`), `nginx` (`rewrite.conf`) or `httpd` (`.htaccess`). Nothing is written when the site has no redirects.

**Start, 404 and crawler files.**

- `start_page` in `site.toml` makes the site root redirect to another page when there is no top-level `index.adoc`.
- A `404.html` is rendered from the theme's `404` layout. Its asset links are root-relative, because the web server serves it from whatever URL was missing.
- The sitemap and `robots.txt` (`allow`, `disallow` or custom text) are written only when `site.toml` sets an absolute site URL.

### Collections and permalinks — *SSG only*

A collection is a folder of pages that are listed, sorted and fed together, such as a blog. By default its pages get ordinary folder-based URLs. A collection can instead set a **permalink pattern**:

```toml
[collections.blog]
path = "blog"
permalink = "/{year}/{month}/{day}/{slug}/"
sort = "pubdate"
feed = true
archives = ["year", "month"]
```

```text
content/blog/my-post.adoc   ->   /2026/10/14/my-post/
```

| Placeholder | Source |
|---|---|
| `{slug}` | `:page-slug:`, otherwise the file name without `.adoc` (and without a leading date, see below) |
| `{year}`, `{month}`, `{day}` | The publication date, zero-padded |
| `{collection}` | The collection's name |
| `{<name>}` | Any other `page-<name>` attribute, slugified, such as `{category}` from `:page-category:` |

The pattern ends in `/` for folder-style URLs; the site's URL style otherwise applies to the last segment.

**Publication date.** Dated placeholders use, in order:

1. `:page-pubdate:` in the header (`2026-10-14`, or a full date and time)
2. a Jekyll-style date at the start of the file name (`2026-10-14-my-post.adoc`, which gives the slug `my-post`)
3. neither: a build error for that page, because a dated URL can't be built without a date

A date without a time is used as written. A date with a time is converted to the site's `timezone` before the day is taken, so a post published at 23:30 local time isn't filed under the next day in UTC. `revdate` is never used for URLs: it means "last updated", and collections sort by publication date (`sort = "pubdate"`). `sort = "draftdate"` and `sort = "revdate"` are also available, for example for a "recently updated" list. `page-draftdate` never affects URLs.

**Links stay source-based.** Authors still write `xref:blog/my-post.adoc[]`. The xref is validated against the source file and rendered with the permalink (through `resolve_xref`, or post-processing before H1), so the same file still links correctly on GitHub.

**Collisions.** Two pages producing the same URL, from a permalink pattern, a folder path or an alias, is a build error that names both files.

**Archive pages.** A pattern like `/{year}/{month}/{day}/{slug}/` implies parent URLs. `archives` generates listing pages for them (`/2026/`, `/2026/10/`, and with `"day"`, `/2026/10/14/`) from the collection's archive layout, so visitors who trim the URL find a list instead of a 404.

**When a URL changes.** Changing a post's date or slug changes its URL. Page aliases cover this: an alias that starts with `/` is a URL rather than a source path, for example `:page-aliases: /2026/10/13/my-post/`. To catch a URL that changed without an alias, `asguard check --previous <sitemap>` reads the sitemap of the currently published site (a URL or a file) and reports every URL in it that no page, alias or redirect now produces. This keeps builds stateless: the published site is the record of what used to exist.

### "Edit this page" links — *SSG only*

When the content is a git checkout, the SSG derives an edit URL for each page from the remote (GitHub, GitLab, Codeberg/Forgejo and Bitbucket patterns are built in), exposed as `page-edit-url`. `edit_url` in `site.toml` overrides the pattern with Antora's placeholders: `{web_url}`, `{refname}`, `{refhash}` and `{path}`. During `serve`, the link points at the local file instead.

### Cross-document xrefs with build-time validation — *acdc today (validation), H1 (rendering)*

- **Validation** needs nothing new: the index pass reads every xref node and checks it against the registry. Broken links are build errors, reported at file and line through `ParseResult::source_location`, even inside included content. This is the feature Markdown SSGs most conspicuously lack, and it is one part of the wider build-time validation described in "The build as a validator".
- **Rendering** goes through `resolve_xref`. The hook maps `guide/install.adoc#prereqs` to the target's real output URL (pretty URLs, base path, moved output) and, when the link text is empty, supplies the target's title or reftext from the registry.
- **Link text follows AsciiDoc's rules across pages.** `[reftext=...]` on a target and `:xrefstyle: basic|short|full` apply to cross-page links as they do within a page. The registry stores each target's section number, caption label and number, so `xref:guide/install.adoc#prereqs[xrefstyle=short]` renders "Section 2.3" consistently wherever it appears.
- **Attributes now give folder-style URLs.** With `relfileprefix=/` and `relfilesuffix=/`, `xref:guide/install.adoc#prereqs[]` renders as `href="/guide/install/#prereqs"`. A prefix of `/` only suits targets written relative to the site root; a #504 reference normalizer, which receives the xref's source location, can rewrite relative targets to root-relative ones first. Link text from the target's title, base paths and moved pages still need `resolve_xref` (H1), or HTML post-processing until then.

### Book doctype and chunking — *H1*

- For `:doctype: book`, split by chapter or part into multiple pages with prev/next navigation, like Asciidoctor's multipage converter. The SSG calls H1's subtree rendering once per chapter, with the whole document's references and footnotes in scope. `resolve_xref` maps in-book anchors to the chapter page that holds them.
- Give `[preface]`, `[appendix]`, `[glossary]`, `[bibliography]` and `[colophon]` sections dedicated templates through block overrides. `SectionKind` already identifies them. Part introductions (`[partintro]`) become each part's landing page.

This turns the SSG into a documentation and book publishing tool, not just a blog engine.

### Index terms become a site-wide index — *acdc today (collection), H1 (anchors)*

The parser models `((term))` and `(((primary, secondary, tertiary)))` as `IndexTerm` nodes holding inline content, including `see` / `see also` relationships. The SSG renders each label to sortable plain text with its own inline-to-text function, and to HTML for display. The `index_anchor` hook lets the SSG choose a stable anchor ID for each occurrence and record it. The generated A–Z index page then links to exact positions across the site. acdc's own per-document `:acdc-index:` catalog stays off. Almost no SSG offers this.

### Site-wide bibliography — *acdc today (collection), H1 (cross-page citations)*

AsciiDoc bibliographies are `[bibliography]` sections whose entries carry anchors (`[[[knuth84,Knuth 1984]]]`), cited with `<<knuth84>>`. acdc puts bibliography entries in the reference catalog. The SSG lifts them into the registry, so:

- a site can keep one shared `references.adoc` and cite from any page with an ordinary `<<knuth84>>`
- every citation is validated, and an unknown or duplicate key is a build error
- the generated bibliography page lists each entry with backlinks to the pages that cite it

A plain `<<knuth84>>` is a local reference in AsciiDoc, so on a page without that anchor acdc leaves it unresolved. H1's `resolve_xref` must therefore also be called for **local targets the document doesn't define**, so the SSG can resolve them against the site registry (a design point in section 4). Until H1, authors write `xref:references.adoc#knuth84[]`.

### Site-wide glossary — *acdc today (collection)*

`[glossary]` sections hold description lists of terms and definitions. The index pass collects them from every page into one registry:

- a generated glossary page merges all terms, alphabetised, with links back to the page that defines each one
- each term gets a stable anchor, so any page can link to a definition with an ordinary xref
- a term defined twice with different text is a build warning

Automatically linking every occurrence of a term is deliberately out of scope: it's noisy, and it hides authors' intent. Explicit xrefs to glossary anchors are validated like any other link.

### Figures, tables and examples as content — *acdc today*

Titled blocks with IDs and auto-numbered captions (`.Request lifecycle` above an image, table, listing or example) are first-class content, not just rendering. The index pass records each one with its caption label, number, title, page and anchor. That enables:

- site-wide or per-book "list of figures", "list of tables" and "all examples" pages. For a single page, the `list-of::` extension built on #504 (branch `nlopes-lists-extension`, a port of asciidoctor-lists) would do this inside acdc, if it lands
- deep links to a specific example from search results, so a search for an API name can land on the code sample rather than the top of the page
- validated xrefs to figures and tables from other pages, with `xrefstyle` producing "Figure 3" or "Table 2, Supported formats"

acdc already numbers captions in the AST, so this is an index pass plus generated pages.

### Source blocks done properly — *acdc today*

Enable acdc's `highlighting` feature and set `:source-highlighter:` as a site default. Use the value `rouge`: acdc highlights with giallo for any value, and `rouge` also highlights when the same page is processed by Asciidoctor. To turn highlighting off, unset the attribute; a value such as `none` still turns it on in acdc. It highlights at build time in pure Rust and supports:

- callouts (`<1>`) linked to callout lists, including XML comment guards and custom `line-comment` prefixes
- `linenums`
- line highlighting (`highlight=`)

Use `:highlight-css: class` so themes control colours. In embedded mode the layout must link the highlighting stylesheet itself; the SSG writes it as `acdc-highlight.css` in the theme's assets. Use `:highlight-style:` to pick a giallo theme, or a light/dark pair such as `github-light,github-dark`; an unknown theme falls back to the default with a warning. With a pair and `:dark-mode: auto`, code follows the reader's colour scheme: the class stylesheet uses `prefers-color-scheme`, and printed code stays light. With class CSS, regenerate the HTML and the stylesheet together when the theme changes (highlighted lines now use the `syntax-hl` class). Pages then need no client-side JavaScript for code.

### STEM — *H1*

Honour `:stem:` with latexmath and asciimath, rendering to MathML at build time. Browser support for MathML Core makes this viable without shipping KaTeX or MathJax. An inline and block override for STEM nodes converts with a pure-Rust LaTeX and AsciiMath to MathML library. Until H1, ship MathJax using the config acdc already exports for embedded use.

The override must use the notation acdc has already resolved on the STEM node, not re-read `:stem:`. acdc now follows Asciidoctor's rules (AsciiMath when `:stem:` is absent, empty or unknown; `latex` and `tex` as LaTeX aliases; block and positional notation overriding the document), and inline formulas keep attribute references as formula text unless `subs="+attributes"` is set. Re-deriving any of that in the SSG would drift from acdc.

### Semantic blocks and roles — *acdc today*

Render admonitions, sidebars, examples, quotes and verse as semantic HTML. `[.role]` maps to CSS classes, so authors can style content without dropping into raw HTML. acdc also has a semantic HTML variant (`HtmlVariant::Semantic`) worth evaluating for the default theme. Themes that want different markup use template overrides (next section).

- **Disclosure without JavaScript.** `[%collapsible]` example blocks render as `<details>`/`<summary>`. Use them for long tables, optional detail and FAQ answers.
- **Content lifecycle.** Roles and named attributes on sections and blocks carry status, for example `[.deprecated]`, `[.experimental]` or `[since=2.0]`. The SSG:
  - renders badges through template overrides
  - records them in the registry, so a generated "deprecated features" or "new in 2.0" page needs no extra authoring
  - combines with conditionals for versioned builds, for example hiding `[until=1.9]` content in the 2.0 docs

  The site config declares which roles and attributes are lifecycle markers, so an unknown or misspelt marker is a build warning.

### Theme template overrides — *H1*

Themes can restyle individual node types by supplying a template for that node. Any node without a template keeps acdc's default HTML. A theme with no templates still gets complete, Asciidoctor-compatible output, so overrides are opt-in per node and existing Asciidoctor CSS keeps working for everything a theme doesn't touch.

**File convention.** Templates live under `templates/blocks/` and `templates/inlines/`, named after the node type, with optional variants:

```text
templates/
├── blocks/
│   ├── admonition.html           # every admonition
│   ├── admonition-warning.html   # [WARNING] admonitions only
│   ├── listing-source.html       # source blocks
│   ├── sidebar.html
│   ├── video-youtube.html        # privacy-friendly, click-to-load YouTube embeds
│   └── section-appendix.html     # sections whose SectionKind is appendix
├── inlines/
│   └── footnote.html
└── macros/
    └── related.html              # template-backed site macros (see below)
```

The most specific variant wins. Variants come from the block style or admonition type, the video provider, `SectionKind` for sections, and the first role. A theme can then restyle `[.callout-box]` sidebars without affecting other sidebars.

**Lookup order.** Each node is looked up in these places, in order:

1. the site's own `templates/`
2. the active theme's `templates/`
3. the embedded default theme
4. acdc's built-in HTML (the hook returns `None`)

The SSG builds this lookup table once per build. Template changes in the dev server reload only that table and the pages that use the affected node types.

The same lookup order applies to layouts, template partials and theme assets (CSS, scripts, fonts, images), like Antora's "supplemental UI": a site can replace one file, such as the favicon or the stylesheet, without copying or forking the theme.

**What a template receives.**

| Variable | Contents |
|---|---|
| `node` | The stable node view: kind, ID, roles, style, title (rendered HTML), caption, attributes and source location |
| `content` | The node's children rendered through the normal pipeline, with hooks still applied, from `HookContext::render_children` |
| `default` | acdc's own HTML for this node, from `HookContext::render_default`, so a template can wrap or decorate it rather than rewrite it |
| `page` | The current page's metadata (title, URL, `:page-*:` attributes) |
| `site` | Read-only access to the registry, for example to link a term or section elsewhere on the site, plus `site.keys`: account identifiers from `site.toml` (analytics, search, site verification) for theme features, as in Antora |

A template that only adds a wrapper is a single line:

```html
<div class="callout-frame">{{ default }}</div>
```

**Scope.** Start with block overrides for the nodes themes most often restyle: admonitions, listing and source blocks, sidebars, examples, quotes and verse, images, video, tables and sections. Inline overrides come later. Inline nodes are far more numerous, so add them only after the phase 0 prototype has measured hook overhead, and only for a short list (footnotes, xrefs, index terms, STEM).

**Safety and errors.**

- Template output is trusted HTML from the theme, but values from documents (`node` attributes, titles) are escaped by MiniJinja's auto-escaping unless a template explicitly marks them safe. This does not apply to `content` and `default`, which are acdc's rendered HTML and include any raw HTML from passthroughs (see "Passthrough policy").
- A template error is a build error that names the template, the node type and the source location of the node being rendered.

**Relationship to other features.** Template-backed macros (later in this section), STEM-as-MathML, special-section rendering, lifecycle badges and responsive images are all applications of the same mechanism. They differ only in which node they override and whether the template or Rust code produces the HTML.

### Structured data from content — *acdc today + SSG only*

Search engines and link previews read JSON-LD. Most of it can come from AsciiDoc the author already wrote, with no extra markup:

| JSON-LD | Source |
|---|---|
| `Article` / `TechArticle` / `BlogPosting` | Doctitle, authors, `page-draftdate` (`dateCreated`), `page-pubdate` (`datePublished`), `revdate` (`dateModified`), `:description:` or summary, `:keywords:` |
| `BreadcrumbList` | The page's position in the directory tree and site navigation |
| `FAQPage` | `[qanda]` description lists, which acdc already renders as `<dl class="qanda">` with `role="doc-qna"` |
| `Book` and chapter pages | `:doctype: book` documents and their chunked chapters |

Open Graph and Twitter card tags come from the same fields. The layout writes them; no template override is needed.

### Localisation — *acdc today*

AsciiDoc already localises its generated text through attributes: `toc-title`, `example-caption`, `figure-caption`, `table-caption`, `appendix-caption`, `chapter-signifier`, `section-refsig`, `last-update-label`, `untitled-label` and so on. `:lang:` sets the document language, and acdc writes it to `<html lang>`.

The SSG builds on this rather than adding a separate i18n system:

- each language directory (for example `content/fr/`) sets `:lang:`, and the SSG supplies that language's label attributes as the "language defaults" layer of the cascade
- the SSG's own interface strings (navigation, "Next page", search) live in the same per-language attribute files, so translators edit one format
- pages that are translations of each other share a `:page-translation-key:`, which drives language switchers and `hreflang` links

### Data-driven tables — *acdc today*

acdc parses CSV, DSV and PSV tables, including CSV pulled in via `include::`, so authors can build comparison pages or changelogs from data files. Note the fixed limits of 100 columns × 1,000 rows per table and 10 MiB per include. Larger data sets need a generated page or a different mechanism. Wrap long tables in a `[%collapsible]` example block when they are secondary to the page.

### Macros as the extension system — *P3 + H1*

Instead of inventing shortcodes, use AsciiDoc's own block and inline macro syntax:

- **Built-in site macros**, such as `pagelist::posts[limit=5,sort=pubdate]`, `children::[]`, `related::[]` and `tags::[]`, implemented in Rust against the registry.
- **Template-backed macros**: a block macro named `related::` can map to `templates/macros/related.html`, receiving its target and attributes.

Prefer AsciiDoc's built-in macros wherever one exists. Embeds are the usual case: `video::abc123[youtube]` and `video::123456[vimeo]` are standard AsciiDoc that acdc already renders, so a privacy-friendly embed is a `video` block override, not a new `youtube::` macro. Content then stays readable on GitHub and in Asciidoctor.

P3 makes site macros visible as nodes. The index pass can then validate them (unknown macro names become build errors) and H1 renders them. Without P3 there is no reliable way to support this, so site macros wait for phase 5 rather than relying on a text-matching workaround. PR #504's registered macros are the likely route: a block macro can return a block or defer to a tree processor that sees the whole document, and an inline macro is evaluated at conversion time. Two gaps remain: unregistered names are not reported, and macro output cannot contain links yet. Wrap site macros in `ifdef::env-site[]` when the page should also read well elsewhere.

The standard `kbd:`, `btn:` and `menu:` UI macros work once the site sets `experimental`, which it does by default.

**Not supported:** counter attributes (`{counter:name}`, `{counter2:name}`). acdc removes them with a warning, so pages that number steps or exercises with counters lose those numbers. Use ordered lists or explicit numbers instead, or add counters to the upstream list if real content needs them.

### Images and assets — *acdc today, H1*

acdc already renders `imagesdir`, figure captions with auto-numbering, `link=` and sizing attributes. It can also embed images (`:data-uri:`) and inline SVG (`opts=inline`), but those reads bypass the include provider, so the site locks `data-uri!` by default and P8 asks for a caller-supplied reader. The asset stage copies, fingerprints and optionally generates responsive image variants. `resolve_asset` maps each image, video and audio target to its fingerprinted URL. Responsive `srcset` markup is an image block override.

### Head and footer injection — *acdc today*

Use AsciiDoc's docinfo mechanism instead of a custom config key for analytics snippets, extra CSS or per-page scripts:

- `:docinfo: shared` with `docinfodir` pointing at the site's `docinfo/` folder gives every page the same `docinfo.html` (head) and `docinfo-footer.html`
- `:docinfo: private` adds `<page>-docinfo.html` next to an individual page
- `docinfosubs` controls attribute substitution in those files, so `{url-analytics}` works inside them

Docinfo is disabled in Secure mode, which is one more reason the SSG sets its safe mode explicitly. In embedded mode the layout places the docinfo content; confirm in phase 0 how acdc exposes it when it is not writing the `<head>` itself.

### External link checking — *acdc today + SSG only, opt-in*

`link:` macros, autolinks and `mailto:` are AST nodes, so the index pass can collect every external URL with its source location. `asguard check --external` checks them with a per-URL cache and rate limits per host, and reports failures at file and line. It stays out of the normal build, because the network makes builds slow and non-reproducible. `window=_blank` and roles such as `role=external` keep controlling rendering as usual.

### The build as a validator — *acdc today, SSG only, P5*

Every reference in a site is checked before anything is published. In one place:

| Check | Mechanism | Severity |
|---|---|---|
| Xrefs to pages, sections, blocks and anchors | Registry lookup in the index pass | Error |
| Citations and glossary links | Same registry | Error |
| Navigation files | Every xref in a `nav.adoc` | Error |
| Page aliases | Duplicate aliases, or an alias that collides with a page | Error |
| Output URLs | Two pages, aliases or redirects producing the same URL | Error |
| Publication dates | A page in a dated permalink collection with no `page-pubdate` or dated file name, or an unparseable date | Error |
| Lifecycle date order | `page-draftdate` later than `page-pubdate`, or `page-pubdate` later than `revdate` | Warning |
| Vanished URLs | URLs in the previously published sitemap that nothing produces any more (`asguard check --previous`) | Warning, opt-in |
| Links to local files | `link:` targets and image `link=` values that point at files in `static/` | Error |
| Unlisted pages | Pages a folder's `nav.adoc` doesn't reach, unless marked `:page-unlisted:` | Warning |
| Includes | Site include provider: missing, outside the sandbox, over the per-include limit, or over the page's total include budget | Error, except `opts=optional` |
| Passthrough content | `pass:[]` macros and passthrough blocks, when the site's passthrough policy is `deny` | Error |
| Site macros | Known macro names and required attributes (needs P3) | Error |
| Lifecycle markers | Declared roles and attributes | Warning |
| Content acdc had to recover | `ParseResult::source_recovery()` | Error in strict builds |
| Any other parser or converter warning (such as a deprecated `toc2`) | acdc's structured warnings | Warning |
| Undefined attribute references | `{typo-name}` (needs P5; until then, an SSG lint pass over text nodes) | Error in strict builds |
| Recommended practices | `acdc-lint` (a workspace crate; git dependency) | Warning |
| External links | `asguard check --external` | Warning, opt-in |

All of them report through the same miette path with file, line and include chain. `asguard check` runs every check without writing output, so it fits in CI and pre-commit hooks.

**Failure level.** One setting decides when a build fails, as in Antora (`runtime.log.failure_level`) and Asciidoctor (`--failure-level`): `--failure-level` or `failure_level` in `site.toml` takes `error` (default), `warn` or `none`. At `warn`, any warning gives a non-zero exit status, like acdc's `convert --fail-on-warnings`. The output is still written either way, so it can be inspected. `--strict` is separate: it promotes recovered content and undefined attribute references from warnings to errors.

**Log format.** `--log-format pretty` (default) prints miette diagnostics; `--log-format json` prints one JSON object per diagnostic (severity, message, file, line, column, include chain) so CI systems can annotate pull requests.

### Passthrough policy — *SSG only*

acdc's safe modes restrict file and network access; they do not sanitise HTML. Passthrough blocks (`++++`) and `pass:[]` macros emit raw HTML, including `<script>`, in every safe mode, as in Asciidoctor. For a site whose authors are trusted, that is a feature: it is AsciiDoc's escape hatch for embeds and one-off markup.

Sites that accept content from untrusted contributors set a passthrough policy in `site.toml`:

| Policy | Effect |
|---|---|
| `allow` (default) | Passthrough content is published as written |
| `deny` | Any passthrough block or `pass:` macro is a build error, found in the index pass |
| `sanitize` | Rendered page HTML is run through an allowlist HTML sanitiser before layouts are applied, after theme overrides, so trusted theme markup is unaffected |

`deny` is the simplest to reason about and suits most documentation sites that take outside pull requests. `sanitize` is for sites that want limited raw HTML from contributors.

---

## 4. Rendering Strategy: Render Hooks

> **Status (2026-12-04).** Upstream PR #504 adds native block renderers (decline, replace, or wrap the default output) and parse-time reference normalizers. It is the expected route for H1. The design below is what the SSG needs; `upstream-issues/02-pr504-extensions-feedback.md` lists what #504 does not yet cover: block kinds other than paragraphs, listings and literal blocks, conversion-time link text, unresolved local IDs, and links in generated content.

acdc's Asciidoctor-compatible HTML stays the renderer, so existing Asciidoctor themes and CSS mostly just work. The SSG takes part in rendering through one interface on the HTML converter (H1), always in embedded mode. Layouts are rendered with MiniJinja (pure Rust, fast), and a default theme is embedded with `rust-embed`, so a bare `build` command works with zero files beyond content.

### The H1 proposal

```rust
pub trait RenderHooks {
    /// Return Some(..) after writing a replacement through `ctx`; None falls back to the default.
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

The hooks are installed on the HTML `Converter` (for example `Converter::with_hooks(Arc<dyn RenderHooks + Send + Sync>)`). PR #504 instead registers per-conversion renderers from `Send + Sync` factories, which fits the same threading model. Requiring `Send + Sync` matches `IncludeLoader::custom`, which is the closest precedent in acdc's API and makes the proposal easier to argue.

`HookContext` gives an override what it needs to work with the default output instead of replacing all of it:

- `write(&str)`: append to the output.
- `render_default(node)`: render this node as acdc normally would. A template can wrap or decorate the default.
- `render_children(node)`: render child blocks or inlines with the default renderer, with hooks still applied.
- `attributes()`: the `TraversalContext` attributes at this position.
- `diagnostics()`: report located warnings through acdc's `Diagnostics`.

A companion `Converter::convert_subtree(&Document, &[Block], …)` renders a section with document-wide references, footnote numbering and caption counters in scope. Book chunking needs it.

**Design points to agree upstream**

- Every method has a default that returns `None`, so the trait can grow without breaking implementers.
- A hook that returns `None` costs one virtual call per node. Measure with a Criterion benchmark, and keep the converter fast when no hooks are installed.
- `resolve_xref` is also called for **local targets the document doesn't define**, not only inter-document ones. That lets the SSG resolve a plain `<<knuth84>>` citation or glossary reference against the site registry, and it is how unresolved local references become validated cross-page links.
- The template engine stays outside acdc. acdc only sees a trait.
- An `html-templated` CLI backend, or `-T templates/` like Asciidoctor, can come later as a thin acdc-cli front end over the same hooks.

### Template data model

AST nodes derive `Serialize`, so MiniJinja can receive them through serde directly. Some fields templates need are skipped in serialization, though (`CrossReference::text`, `xrefstyle` and `role`, for example), and the AST changes between parser releases (0.10.0 changed attributes, positions, TOC entries and index terms). The SSG therefore gives templates:

- a small, stable view type per overridable node (kind, ID, roles, title, attributes, location), defined in the SSG and versioned with the theme API
- `content`: the default-rendered children, from `render_children`
- `default`: the default-rendered node, from `render_default`, so a template can wrap it

This keeps themes independent of acdc's internal AST changes. Section 3's "Theme template overrides" describes the full set of template variables, the file convention and the lookup order.

### Before H1 lands (phases 1–2)

| Feature | Interim approach |
|---|---|
| Cross-document xref URLs and text | Folder-style URLs from `relfileprefix` and `relfilesuffix`; post-process base paths, moved pages and bare-path link text in the HTML |
| Asset fingerprinting | Post-process `src` attributes |
| STEM | Ship MathJax |
| Theme overrides, site macros, term index, chunking | Not available; scheduled after H1 |

All interim code lives in one `postprocess` module in the render crate, so it can be deleted when H1 lands.

### If H1 isn't accepted

Maintain H1 as a small patch on a fork of `acdc-converters-html` and rebase it regularly. The patch is limited to dispatch points in `HtmlVisitor` plus the resolver call sites. The October prototype no longer rebases onto `main`, because upstream rewrote the visitor layer, so a fork would most likely extend #504's renderer dispatch to more block kinds rather than revive the prototype. That is much easier to carry than a re-implemented converter. Writing a full converter on the shared `Visitor` trait is the last resort, using acdc's output as reference behaviour by diffing against it.

---

## 5. Static Binary and Developer Experience

- Target `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. Upstream acdc release binaries target glibc 2.28 or later, so musl builds are this project's responsibility; run them in CI.
- Minimum Rust version: at least 1.88, following `acdc-parser`.
- Avoid C dependencies. acdc's parser and highlighting are pure Rust already. For remote includes, prefer fetching through the site include provider with the SSG's own rustls-based HTTP client over acdc's `network` feature. That keeps one HTTP stack and one allowlist.
- Gate optional heavy features (remote includes, diagram rendering) behind Cargo features, and forward acdc's `highlighting` feature.
- Depend on `acdc-parser` from crates.io, and on the converter crates through a pinned git revision until P4. Run a compatibility build in CI against acdc `main`, because the parser API still has breaking releases (0.10.0 was one; 0.11.0 added a new error variant and option; the unreleased changes after 0.11.0 replace public AST fields with typed reads and rename `Processor` to `Converter`, and PR #504 makes further breaking changes).
- **Dev server**: axum plus `notify`, with WebSocket live reload driven by the include graph. The site include provider can serve an in-memory overlay, so preview builds can parse generated or unsaved content.
- **Error reporting**: use miette with acdc's located `Warning`s and `ParseResult::source_location`, which trace through include chains. Warnings from the include provider and from hooks go through the same path. Treat `ParseResult::source_recovery()` (content acdc dropped or recovered) as a build error in strict builds, and map `IncludeSourceTooLarge`, `IncludeSelectionTooComplex` and `IncludeExpansionTooLarge` to clear messages that suggest `tag=` or `lines=`, and, for the total budget, name the `site.toml` key that raises it. acdc now reports include diagnostics at the column in the original file, even for re-indented includes, so these errors point at the exact source position. Read warnings from the parse result, not from logs: acdc's tracing output no longer contains document text, paths or URLs. All diagnostics also have a JSON form (see "Failure level" and "Log format" in section 3).

---

## 6. Phased Roadmap

| Phase | Focus | Contents | Upstream |
|---|---|---|---|
| 0 | Spike | Content readiness, scale and theme checks (see "Phase 0 checks" in section 1); assert `ParseResult: Send`; build the site include provider (recording + sandbox) and check what else `Unsafe` mode enables; prototype H1 on a branch with two hooks (`resolve_xref`, one block override) to measure overhead and settle the API | Give feedback on PR #504 for H1 and P3 (with the prototype's measurements); file P5–P9; file any content blockers as acdc issues |
| 1 | Single-page MVP | Explicit parser and converter configuration, header-as-metadata (authors, revision, subtitle, keywords), page summaries, attribute cascade, `env-site` and the other built-in attributes, URL style, `--failure-level` and JSON logs, docinfo, embedded HTML conversion in layouts, default theme, highlighting with class CSS, site include provider, include budget setting | None |
| 2 | Site model | Index pass, xref validation and `asguard check`, URL and link-text rewriting (post-processing until H1), sidebar TOC and section nav, collections and taxonomies, glossary and bibliography pages, lists of figures, tables and examples, structured data, localisation, collection permalink patterns with `page-pubdate` and archive pages, passthrough policy, `--strict`, `nav.adoc` navigation files and unlisted-page warnings, page aliases and redirects, start and 404 pages, sitemap and `robots.txt`, "Edit this page" links | H1 through PR #504; P5 and P8 recommended |
| 3 | Includes and speed | Include graph from provider records, incremental builds, dev server with live reload and an in-memory overlay | None |
| 4 | Rich features | Remove post-processing in favour of hooks, theme overrides and template data model, lifecycle badges and reports, cross-page citations, STEM as MathML, site-wide term index, book chunking, feeds, section- and example-level search index with deep links, opt-in external link checking | Needs H1 (#504 plus follow-ups) |
| 5 | Extensibility | Built-in and template-backed site macros, then optionally a sandboxed plugin layer (WASM or Rhai) for macros and post-processors that can't be expressed as templates. Plugins hook into named build events modelled on Antora's generator events: `configLoaded`, `contentDiscovered`, `contentIndexed`, `navigationBuilt`, `pagesRendered`, `beforePublish` and `sitePublished` | Needs P3, H1 (#504 plus follow-ups) |

Phases 1 to 3 now need no upstream changes. The most distinctive pieces, the ones Markdown SSGs can't easily copy, are Phase 2's validated reference graph (xrefs, citations, glossary terms and titled blocks) and Phase 4's term index and book chunking. Validation, the glossary, the bibliography and the lists of figures all work with acdc as it is today, so they make a good early demonstration. The term index and chunking both depend on H1, which makes the phase 0 prototype the most important early conversation with the acdc maintainers.
