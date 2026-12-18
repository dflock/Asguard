# Asguard: an AsciiDoc-native static site generator in Rust (plan v4)

Checked against acdc `main` at `c09d018db` (2026-12-13), which includes the extension API from the #504 split (#551, #553, #554, #565, #566). Phase 0 is done: see `spike/RESULTS.md`. Upstream issue drafts are in `upstream-issues/`; the #504 feedback and its status are in `02-pr504-extensions-feedback.md`. File and line references are to the acdc repository.

## Guiding idea

Most static site generators treat markup as a black box that turns into an HTML string. Asguard treats the **AsciiDoc document model as the site model**:

- Attributes become page and site metadata.
- The section tree becomes navigation.
- Anchors become a global, validated link graph.
- Macros become the extension system.
- Blocks and roles become semantic metadata. A titled figure, an `[abstract]`, a `[qanda]` list or a `[.deprecated]` section says what the content *is*, and the registry indexes it like a page.

Two principles follow:

- **Content stays portable AsciiDoc.** A page should still render acceptably in Asciidoctor, on GitHub and in editor previews. The SSG adds meaning through standard attributes, roles, conditionals and macros, never through new markup. Site-only features sit behind `ifdef::env-site[]`.
- **The build is a validator.** Links, citations, glossary references, includes, macros and attribute references are checked before anything is published, and every problem is reported at file and line.

The integration with acdc follows the same idea: **the parser describes the document, and the SSG decides site-level concerns**. acdc has a narrow caller interface on the input side (include providers). Asguard needs the matching one on the output side (render hooks, H1). acdc's extension API now provides most of it; the conversion-time xref resolver is the main piece still to come.

---

## 1. acdc as the foundation

[acdc](https://github.com/nlopes/acdc) is a Rust AsciiDoc parser and converter. The crates Asguard uses:

- **`acdc-parser`** 0.11.0 on crates.io, plus unreleased changes on `main` that are due as 0.12.0 (minimum Rust 1.88). It turns source into an AST read through typed handles (`DocumentRef`, `*Ref`, matched with `BlockKind` and `InlineKind`), with a preprocessor for includes, conditionals and attributes.
- **`acdc-converters-core`** 0.3.0: shared visitor traits, TOC, xref display, `TraversalContext` (attribute state at each body position), `InlineTextTransform` (plain text from inline content), block renderers and docinfo hooks (`render`, `docinfo`), and subtree selection (`subtree`).
- **`acdc-converters-html`** 0.3.0: an HTML5 converter checked against Asciidoctor, with `Standard` and `Semantic` variants.

The converter crates are `publish = false`, so they come from a pinned git revision.

### What acdc provides today

| Area | What acdc does |
|---|---|
| Syntax | Tables with spans, CSV/DSV/PSV, AsciiDoc cells and nested tables; list continuation; footnotes; index terms with `see`/`see also`; callouts; STEM; tagged and line-range includes with `leveloffset` and `indent`; `ifdef`/`ifndef`/`ifeval` |
| Attributes | `Options::builder().with_attributes(...)` sets values a document cannot override, and `.with_defaults(...)` values it can. `@` (soft set) and `!` (unset) follow AsciiDoc |
| Index data | `references()` (sections, discrete headings, blocks, inline anchors, bibliography entries), `toc_entries()` (with `kind()`, `number()`, `records_heading()`), `footnotes()`, `descendants()`, `ParseResult::conditionals()`, `SectionRef::effective_id()` and `DiscreteHeadingRef::effective_id()`. Section handles compare and hash by node identity |
| Plain text | `acdc_converters_core::InlineTextTransform` extracts text from inline content. With `.references(...)` an xref contributes its target's reference text |
| Includes | `with_include_loader(IncludeLoader::custom(provider))` gives every include read to a caller's `IncludeSourceProvider`, with the target already resolved and checked against the safe mode |
| Locations | `ParseResult::source_location(&Location)` maps any node to its file through include chains. Warnings are structured and located. `source_recovery()` reports content that was dropped or recovered. `with_unknown_block_macro_warnings(true)` warns, located, on `name::target[]` lines whose name isn't built in or registered |
| Embedded output | `RenderOptions { embedded: true }` follows Asciidoctor's embedded mode. It omits docinfo |
| Subtree rendering | `Converter::convert_subtree_to_writer` / `convert_subtree_to_string` render one section or a range of top-level blocks as embedded HTML, with the whole document's section and caption numbers, earlier attribute entries and footnote numbers. The part defines only the footnotes it links to |
| Extensions | `Registry::builder()` registers block macros, block styles, inline macros, tree processors and reference normalizers, through `register(Extension::...)`. `OptionsBuilder::with_extension_registry` makes plain `parse` and `parse_file` run them, alongside the include provider. `BlockRenderer::with_contexts` offers any block kind to a renderer, which can decline, replace (with `render_children` for content) or wrap (`Next::render`). Docinfo hooks for full documents. Registrations are `Send + Sync` |
| Sections | Generated IDs with `idprefix` and `idseparator`, unique on repeats; `== Title [[id]]` sets an ID; no IDs when `sectids` is unset. Discrete headings get IDs and resolve by title. `:sectanchors:` (also `=after`). TOC placements `auto`, `left`, `right`, `preamble`, `macro` and `toclevels` |
| Xrefs | `relfileprefix` and `relfilesuffix` apply to file xrefs in every backend, so `relfileprefix=/` with `relfilesuffix=/` gives `/guide/install/#prereqs`. Reference normalizers rewrite targets with the reference's source location, inside includes too, but can't see the catalog or set link text. Empty link text on a cross-page xref falls back to the URL |
| Highlighting | giallo (pure Rust), behind the `highlighting` feature, with one registry per process. Callouts, `highlight=` and `linenums`. `:highlight-css: class` or inline; `:highlight-style:` takes a theme or a light/dark pair such as `github-light,github-dark`. `:dark-mode: auto` makes code follow the reader's colour scheme, and printed code stays light. Any `source-highlighter` value turns highlighting on; only unsetting it turns it off |
| Other | Front matter stripped into the `front-matter` attribute when `skip-front-matter` is set. `kbd:`, `btn:` and `menu:` with `experimental`. `[%collapsible]` as `<details>`. `[qanda]` as `<dl class="qanda">`. `SOURCE_DATE_EPOCH` for deterministic timestamps. Exported MathJax loader URL, config script and its CSP hash |
| Safety | Safe modes `Unsafe`, `Safe`, `Server` and `Secure`. **The library parser and converter default to `Secure`**, which turns includes into links and disables docinfo. Safe modes do not sanitise HTML: passthroughs emit raw HTML in every mode, as in Asciidoctor |

**Limits** (the include budget, include depth and nesting depths can be changed): 10 MiB of selected text per include; a 64 MiB total include budget per parse (`with_max_total_include_bytes`; repeated includes count each time); 10 MiB for remote responses; `indent=` up to 4096; tables up to 100 columns × 1,000 rows; include depth 64 (`max-include-depth`). Blocks nested more than 12 deep are a parse error, and inline markup more than 8 deep stays as text with a warning (`with_max_block_depth`, `with_max_inline_depth`).

### Constraints that shape the design

1. **Output-side hooks are partial.** Block renderers cover every block kind, but there is no conversion-time xref resolver yet (promised upstream), no way for a renderer to capture default output as a string, no inline renderers, and no asset or index-anchor resolvers.
2. **Unregistered macros are paragraph text.** `pagelist::posts[]` is text unless registered. A misspelt block macro gives a located warning when `with_unknown_block_macro_warnings(true)` is set; a misspelt inline macro (`tga:widget[]`) gives none.
3. **Undefined attribute references are silent in body text.** `{product-nmae}` stays in the output with no warning. `attribute-missing` works for include targets only.
4. **Counters are not supported.** `{counter:name}` is removed with a warning.
5. **STEM is emitted as MathJax delimiters,** not MathML.
6. **Index-term anchors are counter-based** (`_indexterm_N`) and per document. The collected entries are crate-private.
7. **Generated content can't link out.** `InlineSpec`, the output of inline macros and generated blocks, links only within the same document. Upstream accepts link variants for later. `DocumentEditor::replace_source` can add links, but only in paragraphs, and those xrefs skip reference normalizers.
8. **No built-in multipage output, and no `sectlinks`.** Subtree rendering is the building block; links between chunks still point at `#id`.
9. **Image reads bypass the include provider.** `:data-uri:` embeds any readable file (the MIME type comes from the extension alone), and SVG `opts=inline` reads files from anywhere in `Unsafe` mode.
10. **`docdir`, `docfile` and `user-home` expand to local paths** below `Server` mode. Callers can't override them for file input. Parsing from a string keeps a caller's `docdir` and `docfile`, but not `user-home`, and warnings lose the page's file name.
11. **A refused include gives a generic warning.** The provider's error message is dropped.
12. **The HTML `Converter` is not `Send`** (it uses `Rc`): create one per thread. `ParseResult` is `Send + Sync`, so render threads can share it in an `Arc`; include providers, extension registrations, renderers and docinfo hooks are `Send + Sync` and shared.
13. **Extensions cost memory.** Registering even one normalizer raised the peak for 14,000 pages from about 1,670 to 2,090 MiB, and parsing was roughly 10–20% slower (noisy timings).
14. **The API still changes.** The extension API merged on 2026-12-08 and 2026-12-09, and its registration calls and the parser `Options` type changed again on 2026-12-13. The resolver is planned as a non-breaking addition, so pin a revision and run a compatibility build against `main` in CI.

### Upstream asks

| ID | Ask | Status | Draft |
|---|---|---|---|
| **H1** | Output-side hooks | **Mostly merged.** Done: renderers for every block kind, subtree rendering, normalizers. Promised: conversion-time xref resolver (URL and link text). Open: capture of default output on the render host, asset and index-anchor resolvers | `02-pr504-extensions-feedback.md` |
| **P3** | Site macros as located nodes, with validation of unknown names | **Mostly merged.** Registered block and inline macros, deferred tree processors, unknown block-macro warnings. Open: links in generated content (accepted for later), unknown inline-macro warnings | same |
| P5 | Honour `attribute-missing=warn` in body text, with located warnings | Recommended (173 silent references on the real site) | `04-parser-warn-undefined-attributes.md` (#621) |
| P8 | Route `data-uri` and inline SVG reads through a caller reader, or confine them to a configurable root | Recommended | `08-html-image-reads-bypass-include-loader.md` (#628) |
| P6 | Honour a caller's `user-home`, as Asciidoctor does, and allow concealing `docdir` and `docfile` for file input | Optional | `05-parser-conceal-local-paths.md` (#622) |
| P10 | Confine `docinfodir` in `Safe` and `Server` modes, as Asciidoctor does | Optional; Asguard reads docinfo itself | `09-html-docinfodir-not-confined.md` (#629) |
| P7 | Keep the provider's message in include warnings | Optional | `06-parser-include-provider-error-message.md` (#623) |
| P9 | Document which `source-highlighter` values enable highlighting | Optional | `07-html-source-highlighter-values.md` (#627) |
| P2 | Separate the built-in include boundary from the base directory, and resolve symlinks | Optional; the site provider makes it unnecessary | not drafted |
| P4 | Publish the converter crates | Optional | not drafted |

H1 and P3 were one conversation on #504, posted 2026-12-05 and answered 2026-12-06; the work merged as #551, #553, #554, #565 and #566. #504 closed on 2026-12-09, with the remaining requests in the maintainer's own tracker. Drafts 04–09 (P5–P10) are all filed: #621–#623 and #627–#629; #504 didn't cover them.

---

## 2. Phase 0 results

The spike (`spike/`) checked what affects Asguard, not acdc's Asciidoctor compatibility, which acdc tests itself.

- **Readiness.** The existing 140-page site parses and renders with no errors and no acdc blockers. Findings are content work: 111 pages without a `= Title` (Pelican metadata), 18 skipped heading levels, 6 pages with missing or sandbox-refused includes, and 173 undefined attribute references (`{static}`, `{filename}`) that acdc doesn't report.
- **Scale.** 14,140 pages (54.5 MiB), 8 threads: about 2 s to parse while keeping every AST, about 1.5 s to render with highlighting, and about 1,740 MiB peak memory. Extensions add about 420 MiB. Keeping all ASTs is fine at this size. Upstream #617 (open) reports large cuts in parser memory; re-measure when it merges. An owned index with drop-and-reparse stays a fallback for much larger sites or small CI machines.
- **Threading.** `ParseResult: Send + Sync` is confirmed, and one `Converter` per rayon thread works.
- **Upstream API churn.** The spike needed a one-line change for `main` at `c09d018db` (`Options` lost its lifetime parameter). Readiness findings are identical and scale is unchanged.
- **Extension API.** `spike/src/bin/extensions.rs` checks the pieces this plan relies on together: the include provider alongside extensions, a normalizer (inside includes too), a site macro with links, a theme wrapper on nested admonitions, and section rendering.
- **Include provider.** It works as designed: it records every read (including attributes-only files and missing optional ones) and refuses paths outside the root, symlinks included.
- **Hooks.** An October prototype offered every block to a hook and resolved xrefs. Overhead was within noise (282,800 declined calls on 14,000 pages). It informed the #504 feedback, and acdc's merged renderer API now covers the block half; the prototype is retired.
- **Still to do:** theme compatibility spot checks while building the default theme.

---

## 3. Architecture

A Cargo workspace: **core** (site model, registry, include provider, pipeline), **render** (acdc block renderers, MiniJinja templates, layouts) and **cli**.

### Build pipeline

1. **Discover.** Walk the content tree. Files prefixed with `_` or in `partials/` are include-only.
2. **Parse** in parallel with rayon with the site's extension `Registry` in the parser options (site macros and a reference normalizer), one result per page, each with its own site include provider, with unknown block-macro warnings on.
3. **Index.** Build a site registry from each document's references (including discrete headings), TOC entries, header attributes, summaries, index terms, bibliography and glossary entries, titled blocks, lifecycle markers, external URLs, image targets and site macros. Store each page's include set. Parse `nav.adoc` files.
4. **Resolve.** Compute output URLs, register page aliases, and validate xrefs, navigation entries, local file links and image targets against the registry.
5. **Render.** Convert each AST in embedded mode with a per-thread `Converter` and the SSG's block renderers, which read the registry for macro output and template overrides (and, once upstream adds it, the xref resolver for link text). Book pages are split with subtree rendering. Then apply layouts.
6. **Emit** pages, feeds, the search index, the term index, redirects, a 404 page, and (with a site URL) the sitemap and `robots.txt`.

Indexing before rendering is the key decision: every page knows every other page's titles, anchors and attributes before any HTML is written. Rendering reads the registry and never modifies documents.

### Parser and converter configuration

The library defaults (`Secure`) are wrong for an SSG, so every setting is explicit:

| Setting | Value | Why |
|---|---|---|
| Parser safe mode | `Unsafe` with the site include provider | Includes resolve relative to the containing file, as in Asciidoctor; the provider enforces the sandbox |
| Converter safe mode | `Unsafe` | `Safe` would confine inline SVG to the page's own folder, which breaks shared image folders. The index pass validates image targets instead (section 4, "Images and assets") |
| `with_attributes` (locked) | `env=site`, `env-site`, `site-gen=asguard`, `site-gen-asguard`, `site-title`, `site-url`, the built-in page attributes, `experimental`, `skip-front-matter` (when migrating), `data-uri!` (unless the site enables embedding), `docinfodir`, CLI `-a` values, profile attributes | Documents cannot override these |
| `with_defaults` | Site config, language labels, per-directory `_attributes.adoc`, `source-highlighter=rouge`, `highlight-css=class`, `highlight-style`, `docinfo` | Documents can override these |
| `allow-uri-read` | Only when the site enables remote includes | A document cannot grant itself this |
| Compatibility mode | `CompatibilityMode::Asciidoctor`, set explicitly | Stable parsing if the upstream default changes |
| `with_unknown_block_macro_warnings` | `true` | A misspelt block macro is a located warning, promoted to an error |
| Extension registry | Site macros, tree processors, a reference normalizer; shared across threads | Set with `with_extension_registry`, so `parse_file` runs them |
| `with_max_total_include_bytes` | From `site.toml`, default 64 MiB | Documents cannot raise it |
| Environment | `SOURCE_DATE_EPOCH` in reproducible builds | Deterministic timestamps |

---

## 4. Features

Each feature names what it needs: **acdc** (works today), **SSG** (Asguard's own work), **P3**, **P5** or **H1**.

### Header as metadata — *acdc*

The `= Title`, author line, revision line and `:attribute:` entries are the metadata; no front matter.

- **Page keys** use an Antora-style `:page-*:` prefix (`:page-layout:`, `:page-tags:`). Read them from the header attributes; values set later in the body are separate attribute events.
- **Standard keys first.** `:description:` and `:keywords:` become `<meta>` tags, and `:keywords:` is the fallback for `:page-tags:`.
- **Title and subtitle** (`= Main Title: Subtitle`) feed the page title, `<title>` and Open Graph.
- **Authors.** Each author becomes a byline entry, an author page and a feed `<author>`. Profiles (bio, avatar) live in site config.
- **Lifecycle dates:**

  | Stage | Attribute | Used for |
  |---|---|---|
  | Drafted | `:page-draftdate:` | Display only, and `dateCreated` |
  | Published | `:page-pubdate:` | Dated permalinks, collection order, feed `<published>`, `datePublished` |
  | Last revised | `revdate` (revision line) | "Last updated", feed `<updated>`, `dateModified` |

  `revdate` never drives URLs, so a typo fix doesn't move a post. Dates out of order produce a warning. `revnumber` labels versioned docs, and `revremark` becomes a "what changed" note.
- **Migration.** `skip-front-matter` strips YAML front matter into the `front-matter` attribute for serde. Replace deprecated `toc2` with `:toc: left`.

### Page summaries — *acdc*

Listings, feeds, search and `<meta name="description">` take, in order: `:description:`, an `[abstract]` block, or the preamble truncated at a block boundary. Summaries render through the normal pipeline; `InlineTextTransform` gives the plain-text form.

### Layered attributes — *acdc*

Site config, then language defaults, then per-directory `_attributes.adoc`, then the document header, then CLI `-a`. The first three go in `with_defaults` and the CLI in `with_attributes`. Per-directory files are parsed once per folder and their header attributes lifted into the defaults. Attribute references give site-wide variables with no shortcode syntax, and a `url-*` convention keeps external URLs in one place.

### Includes and the site include provider — *acdc + SSG*

Tagged regions, line ranges, `leveloffset` and `indent` make **literate docs** (code samples included from real source) and **precise incremental rebuilds** (the include graph says which pages a partial affects).

One `IncludeSourceProvider` per page parse:

```rust
struct SiteIncludes {
    site_root: PathBuf,              // canonicalized
    remote: Option<RemotePolicy>,    // None unless the site enables remote includes
    seen: Mutex<Vec<IncludeRecord>>,
}

impl IncludeSourceProvider for SiteIncludes {
    fn open(&self, target: &IncludeSourceTarget) -> Result<IncludeSource, IncludeSourceError> {
        // 1. Record the resolved target, found or not.
        // 2. Canonicalize (resolving symlinks); refuse anything outside site_root.
        // 3. Read from disk, or from the dev server's in-memory overlay.
    }
}
```

- **Recording** catches attributes-only includes and missing `opts=optional` targets. Includes in inactive conditionals or outside a `lines=` selection aren't read, which is right for dependency tracking.
- **Sandbox refusals** are reported from the provider's own records, since acdc's warning drops the reason (P7).
- **Remote includes** stay off unless enabled. Then an allowlist of hosts applies, the caller sets `allow-uri-read`, and the provider fetches with the SSG's own HTTP client.
- **Fallback** if the provider ever proves unsuitable: `Safe` mode with `with_base_dir(site_root)`, with root-relative entry includes and no symlink checks (P2 would fix both).

Keep each selection under 10 MiB and each page under the include budget. Error messages for the size limits suggest `tag=` or `lines=` and name the `site.toml` key for the budget.

### Conditionals as build profiles — *acdc*

`--profile draft` sets `draft`, and `ifdef::draft[]` content appears only in preview builds. The same mechanism handles product editions. Profile attributes are part of every page's build key.

The SSG always sets `env=site` and `env-site` (as Antora does) and `site-gen-asguard`, so content can adapt:

```asciidoc
ifdef::env-site[]
pagelist::guides[limit=5]
endif::[]
ifndef::env-site[]
See the link:guides/[guides folder].
endif::[]
```

### Built-in site and page attributes — *SSG*

Locked attributes passed into every parse, as in Antora:

| Attribute | Value |
|---|---|
| `env`, `env-site` | `site`, set |
| `site-gen`, `site-gen-asguard` | `asguard`, set |
| `site-title`, `site-url` | From `site.toml` |
| `page-relative-src-path` | Path relative to the content root |
| `page-url` | Published URL |
| `page-edit-url` | "Edit this page" URL, when configured |
| `page-origin-url`, `page-origin-refname` | Repository URL and branch, for a git checkout |

Templates see custom page attributes without the `page-` prefix (`:page-layout:` becomes `page.attributes.layout`).

### Sections and TOC — *acdc*

- Expose TOC entries to templates as data, so a layout can place the TOC in a sidebar. `kind()` identifies special sections and `number()` gives the number. When the layout owns the TOC, unset `toc` for the converter.
- Generated section IDs give stable deep links. With `sectids` unset, headings without an explicit ID have none, and the index must not invent one.
- Discrete headings stay out of navigation but are link targets, so the index records them.
- `:sectanchors:` gives self-links. Clickable headings (`sectlinks`) are a section renderer in the theme.

### Navigation files — *acdc + SSG*

Navigation follows the folder tree, ordered by `:page-nav-order:` then title, unless a folder has an Antora-style `nav.adoc`: a nested unordered list of xrefs, links and text.

- Every xref in a navigation file is validated.
- Empty link text uses `navtitle`, then `reftext`, then the page title. An xref to a section uses that section's title.
- Navigation files can include partials.
- Pages a `nav.adoc` doesn't reach produce a warning, unless marked `:page-unlisted:`.
- Breadcrumbs and previous/next links follow the navigation tree.

### URLs, redirects and aliases — *SSG*

- **URL style** in `site.toml`: `indexify` (default, `guide/install/`), `html` or `drop`. `index.adoc` maps to its folder.
- **Page aliases.** `:page-aliases: setup.adoc, guide/getting-started.adoc` claims old source paths, and entries starting with `/` claim old URLs. Each gets a redirect, and xrefs to old paths still resolve. Duplicate or colliding aliases are errors.
- **Redirect output** via `redirect_facility`: `static` (meta refresh, default), `netlify`, `gitlab`, `nginx` or `httpd`.
- **Start page, 404 and crawlers.** `start_page` redirects the root when there's no `index.adoc`. `404.html` uses root-relative assets. The sitemap and `robots.txt` are written only with an absolute site URL.

### Collections and permalinks — *SSG*

```toml
[collections.blog]
path = "blog"
permalink = "/{year}/{month}/{day}/{slug}/"
sort = "pubdate"          # or "draftdate", "revdate"
feed = true
archives = ["year", "month"]
```

- Placeholders: `{slug}` (`:page-slug:` or the file name), `{year}`, `{month}` and `{day}` (from the publication date), `{collection}`, and `{<name>}` for any `page-<name>` attribute.
- The publication date is `:page-pubdate:`, or a Jekyll-style date prefix on the file name. Without either, a dated pattern is a build error. Dates with times are converted to the site `timezone` before the day is taken.
- Authors still write `xref:blog/my-post.adoc[]`; it is validated against the source and rendered with the permalink.
- Two sources producing one URL is an error that names both. `archives` generates listing pages for parent URLs.
- `asguard check --previous <sitemap>` reports URLs in the published sitemap that nothing produces any more, so a date or slug change without an alias is caught.

### "Edit this page" — *SSG*

For a git checkout, derive `page-edit-url` from the remote (GitHub, GitLab, Codeberg/Forgejo and Bitbucket built in). `edit_url` in `site.toml` overrides it with `{web_url}`, `{refname}`, `{refhash}` and `{path}`. During `serve` it points at the local file.

### Cross-page xrefs — *acdc (validation and URLs), H1 (link text)*

- **Validation** is an index-pass lookup, with errors at file and line, even inside includes.
- **URLs.** A reference normalizer, which receives the xref's source location, rewrites relative targets (including ones inside includes) to root-relative ones and applies page aliases. `relfileprefix=/` and `relfilesuffix=/` then give folder-style URLs.
- **Link text** needs the conversion-time resolver upstream has promised: empty text takes the target's title or reftext from the registry, and `[reftext=...]` and `:xrefstyle:` apply across pages as within one. Until then, post-process the HTML; acdc currently shows the URL.

### Book doctype and chunking — *acdc, H1 (cross-chunk links)*

Split `:doctype: book` by chapter or part with previous/next navigation, using `convert_subtree_to_writer` with `Subtree::Section`: numbers, earlier attribute entries and footnote numbers match the whole book, and each chunk defines only the footnotes it uses. In-book anchors map to their chapter page through the xref resolver once it lands; until then, post-process `href="#id"` against the index's anchor-to-chapter map. `[preface]`, `[appendix]`, `[glossary]`, `[bibliography]` and `[colophon]` get dedicated templates, and `[partintro]` becomes a part's landing page.

### Site-wide term index — *acdc (collection), H1 (anchors)*

`((term))` and `(((primary, secondary, tertiary)))` are index-term nodes with `see` / `see also`. The SSG sorts labels by their plain text, picks a stable anchor for each occurrence through an index-anchor hook, and generates an A–Z page linking to exact positions across the site. acdc's per-document `:acdc-index:` catalog stays off.

### Bibliography and glossary — *acdc (collection), H1 (cross-page citations)*

- Bibliography entries (`[[[knuth84,Knuth 1984]]]`) are in the reference catalog. A shared `references.adoc` can be cited from any page. Citations are validated, and the bibliography page lists backlinks.
- A plain `<<knuth84>>` on a page without that anchor stays unresolved. Normalizers can't tell whether the page defines it, so this waits for the promised resolver, which is also called for **local targets the page doesn't define**. Until then, authors write `xref:references.adoc#knuth84[]`.
- `[glossary]` description lists from every page merge into one alphabetised glossary page, with stable anchors. A term defined twice with different text is a warning. Terms aren't auto-linked.

### Figures, tables and examples — *acdc*

Titled blocks with IDs and numbered captions are indexed with their label, number, title, page and anchor. That gives site-wide lists of figures, tables and examples, deep links from search results to a specific example, and validated cross-page xrefs with `xrefstyle` ("Figure 3"). acdc's `list-of::` extension (merged, `lists` feature) does single-page lists; it uses hard breaks on purpose, to match asciidoctor-lists.

### Source blocks — *acdc*

Enable `highlighting` and default `source-highlighter` to `rouge`: acdc highlights with giallo for any value, and Asciidoctor also highlights with `rouge`. Unset it to turn highlighting off; `none` still turns it on. Use `:highlight-css: class` so themes control colours, and have the SSG write `acdc-highlight.css` into the theme assets, regenerated with the HTML. A light/dark `highlight-style` pair with `:dark-mode: auto` follows the reader's colour scheme. No client-side JavaScript is needed.

### STEM — *acdc (blocks), H1 (inline)*

Render `:stem:` content to MathML at build time with a pure-Rust LaTeX and AsciiMath converter. Block STEM is a renderer for `BlockContext::Stem`, possible now; inline `stem:[]` needs an inline override, which nothing upstream offers yet. Overrides use the notation acdc already resolved on the node rather than re-reading `:stem:`. Until inline STEM can be overridden, layouts load MathJax with acdc's exported loader URL and config script; the config's CSP hash lets a site keep a strict Content Security Policy.

### Semantic blocks and roles — *acdc*

- `[.role]` maps to CSS classes. Evaluate `HtmlVariant::Semantic` for the default theme.
- `[%collapsible]` gives `<details>` disclosure without JavaScript.
- **Lifecycle markers.** Roles and attributes such as `[.deprecated]`, `[.experimental]` or `[since=2.0]` render as badges (template overrides), are indexed for "deprecated features" or "new in 2.0" pages, and combine with conditionals for versioned builds. The site declares its markers, so a misspelt one is a warning.

### Theme template overrides — *acdc*

A theme overrides individual block types through block renderers declared with `with_contexts`; every other node keeps acdc's HTML, so Asciidoctor CSS keeps working. A replacing renderer uses `open_block` and `title` for the standard wrapper and caption, and `render_children` for content.

```text
templates/
├── blocks/
│   ├── admonition.html          # every admonition
│   ├── admonition-warning.html  # [WARNING] only
│   ├── listing-source.html
│   ├── video-youtube.html       # privacy-friendly embeds
│   └── section-appendix.html
├── inlines/
│   └── footnote.html
└── macros/
    └── related.html             # template-backed site macros
```

- **The most specific variant wins.** Variants come from the block style or admonition type, the video provider, the section kind and the first role.
- **Lookup order:** the site's `templates/`, then the theme's, then the embedded default theme, then acdc's HTML. The same order applies to layouts, partials and theme assets, so a site can replace one file without forking a theme.
- **Template variables:**

  | Variable | Contents |
  |---|---|
  | `node` | A stable view defined by the SSG: kind, ID, roles, style, title, caption, attributes, location |
  | `content` | Children rendered through the pipeline, with overrides still applied |
  | `default` | acdc's HTML for this node, so a template can wrap it: `<div class="frame">{{ default }}</div>`. Until the render host can capture output as a string, the template is rendered with a sentinel in place of `{{ default }}`, split there, and the halves written around `Next::render`; filters on `default` aren't supported |
  | `page` | Page metadata |
  | `site` | Read-only registry access and `site.keys` (analytics, search and verification IDs) |

- `node` is an SSG-defined view, not the AST. Only `DocumentRef` and `ContentRef` serialize, and the AST still changes between releases, so the view keeps themes stable.
- **Scope.** Start with admonitions, listings, sidebars, examples, quotes, verse, images, video, tables and sections. Inline overrides (footnotes, xrefs, index terms, STEM) need an upstream inline renderer.
- Document values are auto-escaped; `content` and `default` are trusted acdc HTML. A template error names the template, node type and source location.

### Structured data — *acdc + SSG*

| JSON-LD | Source |
|---|---|
| `Article` / `TechArticle` / `BlogPosting` | Title, authors, the three lifecycle dates, description or summary, keywords |
| `BreadcrumbList` | Directory tree and navigation |
| `FAQPage` | `[qanda]` lists |
| `Book` | `:doctype: book` and its chapters |

Open Graph and Twitter tags come from the same fields, written by the layout.

### Localisation — *acdc*

AsciiDoc localises generated text through attributes (`toc-title`, `figure-caption`, `chapter-signifier`, `last-update-label` and so on), and `:lang:` sets `<html lang>`. Each language directory sets `:lang:` and gets that language's label attributes as the "language defaults" layer. The SSG's own interface strings live in the same files. `:page-translation-key:` links translations for language switchers and `hreflang`.

### Data-driven tables — *acdc*

CSV, DSV and PSV tables, including ones pulled in by `include::`, build comparison pages and changelogs from data files, within the 100 × 1,000 table limit. Long secondary tables go in a `[%collapsible]` example.

### Macros as the extension system — *acdc, P3 (links)*

- **Built-in site macros** such as `pagelist::posts[limit=5,sort=pubdate]`, `children::[]`, `related::[]` and `tags::[]`, in Rust against the registry.
- **Template-backed macros**: `related::` maps to `templates/macros/related.html`.
- Prefer built-in AsciiDoc: `video::abc123[youtube]` is standard, so a privacy-friendly embed is a `video` override, not a new macro. `kbd:`, `btn:` and `menu:` work with `experimental`, which the site sets.
- Site macros use acdc's registered macros: a block macro returns a block or defers to a tree processor that sees the whole document. Unknown block-macro names are located warnings. Links in generated content (`pagelist::`, `tag:`) are accepted upstream for later; until then, a site macro defers, and its tree processor calls `replace_placeholder` with a paragraph and then `replace_source` with link markup. The result is one paragraph, not a list, and the macro must write final targets, because normalizers don't see those xrefs. Macros that need a real list of links use post-processing. Unknown inline-macro names need an SSG lint pass. Wrap site macros in `ifdef::env-site[]` for pages that must read well elsewhere.
- **Not supported:** counters. Use ordered lists or explicit numbers.

### Images and assets — *acdc, SSG, H1*

acdc renders `imagesdir`, numbered figure captions, `link=` and sizing. The asset stage copies, fingerprints and optionally makes responsive variants. `srcset` and `<picture>` markup is a block renderer for `BlockContext::Image`, possible now. Fingerprinted URLs everywhere else (inline images, posters) need the asset resolver asked for upstream; until then, post-process `src`.

Because image reads bypass the include provider (P8), the site locks `data-uri!` by default, and the index pass resolves every image target with `opts=inline` (and every image target, if a site enables `data-uri`) the way acdc will. A target outside the site root is a build error. The same pass records images as page dependencies.

### Head and footer content — *SSG*

Embedded output omits docinfo, so the SSG reads docinfo files itself: `docinfo.html`, `docinfo-header.html` and `docinfo-footer.html` from the site's locked `docinfodir` (`:docinfo: shared`), and `<docname>-docinfo*.html` next to a page (`private`). It applies attribute substitution following `docinfosubs`, and the layout places them in the head, after `<body>` and before `</body>`. A site can also emit a Content Security Policy, using acdc's exported MathJax config hash.

### External link checking — *acdc + SSG, opt-in*

`link:` macros, autolinks and `mailto:` are AST nodes with locations. `asguard check --external` checks them with a per-URL cache and per-host rate limits, outside the normal build.

### The build as a validator — *acdc, SSG, P5*

| Check | Mechanism | Severity |
|---|---|---|
| Xrefs to pages, sections, discrete headings, blocks and anchors | Registry lookup | Error |
| Citations and glossary links | Registry | Error |
| Navigation files | Every xref in `nav.adoc` | Error |
| Page aliases and output URLs | Duplicates and collisions | Error |
| Publication dates | Missing or unparseable in a dated collection | Error |
| Lifecycle date order | Draft after publish, or publish after `revdate` | Warning |
| Vanished URLs | `asguard check --previous` | Warning, opt-in |
| Links to local files | `link:` and image `link=` targets in `static/` | Error |
| Image reads | `opts=inline` (and `data-uri`) targets outside the site root | Error |
| Unlisted pages | Not reached by a folder's `nav.adoc` | Warning |
| Includes | Missing, outside the sandbox, over a size limit or the page budget | Error, except `opts=optional` |
| Passthrough content | When the policy is `deny` | Error |
| Site macros | Unknown block-macro warnings (acdc), required attributes (registry), unknown inline-macro names (SSG lint) | Error |
| Lifecycle markers | Declared roles and attributes | Warning |
| Recovered content | `ParseResult::source_recovery()` | Error in strict builds |
| Other acdc warnings | Structured warnings | Warning |
| Undefined attribute references | P5; until then, an SSG lint pass over text nodes with `CompatibilityMode::attribute_references` | Error in strict builds |
| Local paths in output | Output containing the site root or home path (until P6) | Error |
| Recommended practices | `acdc-lint` (git dependency) | Warning |
| External links | `asguard check --external` | Warning, opt-in |

Everything reports through miette with file, line and include chain, or as one JSON object per diagnostic with `--log-format json`. `asguard check` runs all checks without writing output. `--failure-level error|warn|none` (or `failure_level` in `site.toml`) decides when the exit status is non-zero; output is written either way. `--strict` promotes recovered content and undefined attributes to errors.

### Passthrough policy — *SSG*

acdc's safe modes don't sanitise HTML, and passthroughs emit raw HTML, including `<script>`. `site.toml` chooses `allow` (default), `deny` (a passthrough is a build error, found in the index pass) or `sanitize` (page HTML goes through an allowlist sanitiser before layouts, so theme markup is unaffected).

---

## 5. Rendering

acdc's Asciidoctor-compatible HTML stays the renderer, always in embedded mode, so existing Asciidoctor themes mostly work. Layouts use MiniJinja, and a default theme is embedded with `rust-embed`, so `build` works with nothing but content.

### H1 status

| Need | Status on `main` |
|---|---|
| Block overrides for every block kind, nested blocks included | **Done.** `BlockRenderer::with_contexts`, `render_children`, re-entrant dispatch |
| Default output both streamed (to wrap) and as a string (for `{{ default }}`) | **Streamed: done** (`Next::render`). **String: open.** acdc captures output internally (`CaptureOutput`), but the render host doesn't expose it |
| Conversion-time xref resolution (URL and link text) for inter-document targets and local targets the page doesn't define | **Promised** by the maintainer as a non-breaking addition. Normalizers cover URLs meanwhile |
| Links in generated content | **Accepted for later.** List items with same-document links work, and `replace_source` adds any link to a paragraph |
| Subtree rendering for book chunking | **Done.** `convert_subtree_to_writer` / `convert_subtree_to_string` |
| Asset and index-anchor resolvers | **Asked**; the follow-up on #504 explains both. Not blocking |
| Low overhead when nothing is registered | **Done.** Undeclared blocks skip dispatch; without renderers it's one `Option` check |

The template engine stays outside acdc: acdc only sees renderer traits.

### Before the remaining H1 pieces

| Feature | Interim approach |
|---|---|
| Cross-page xref URLs | A reference normalizer plus `relfileprefix` and `relfilesuffix` (no post-processing needed) |
| Link text, `<<knuth84>>` on a shared page, links between book chunks | Post-process the HTML until the resolver lands |
| `{{ default }}` in templates | Render the template around a sentinel and write the halves around `Next::render` |
| Links from site macros | `replace_source` with link markup in a paragraph; post-process for lists |
| Asset fingerprinting outside image blocks | Post-process `src` |
| Inline STEM | MathJax; block STEM can use MathML through a renderer now |
| Term index anchors | Read acdc's `_indexterm_N` order, or post-process the anchors |

All interim code lives in one `postprocess` module, removed piece by piece as upstream lands each resolver.

### If the resolver isn't accepted

Keep the post-processing for link text and cross-chunk links: it's contained, and acdc's located warnings already cover validation. A small fork of `acdc-converters-html` that adds the resolver calls is the fallback if post-processing proves fragile.

---

## 6. Packaging and developer experience

- **Targets:** `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. Upstream release binaries are glibc 2.28+, so musl builds are tested in Asguard's CI.
- **Rust:** 1.88 minimum, following `acdc-parser`.
- **No C dependencies.** acdc's parser and highlighting are pure Rust. Remote includes go through the provider with the SSG's rustls HTTP client, rather than acdc's `network` feature.
- **Features:** remote includes and diagram rendering behind Cargo features; forward `highlighting`.
- **Dependencies:** all acdc crates from one pinned git revision. Parser 0.12.0 will put the typed read API on crates.io, but the converters are unpublished and must use the same parser, so the pin stays until they are published (P4). CI also builds against acdc `main`.
- **Dev server:** axum and `notify`, with WebSocket live reload driven by the include graph, and the provider's in-memory overlay for unsaved content.
- **Errors:** miette with acdc's located warnings and `source_location`, which trace include chains. Provider and renderer warnings take the same path. Include diagnostics point at the exact source column. Read warnings from the parse result, not logs.

---

## 7. Roadmap

| Phase | Focus | Contents | Upstream |
|---|---|---|---|
| 0 | Spike | **Done.** Readiness, scale, threading, include provider, `Unsafe`-mode audit, hooks prototype | #504 comment posted and answered; P5–P10 filed as #621–#623 and #627–#629 |
| 1 | Single-page MVP | Explicit configuration, header metadata, summaries, attribute cascade, built-in attributes, URL style, failure level and JSON logs, docinfo in layouts, embedded conversion in layouts, default theme (with theme compatibility checks), class-CSS highlighting, site include provider, include budget, image-target validation | None |
| 2 | Site model | Index pass, xref validation and `asguard check`, a reference normalizer for URLs, link-text post-processing (until the resolver), unknown-macro warnings, theme overrides with block renderers and the template data model, sidebar TOC and section nav, collections, taxonomies and permalinks, glossary and bibliography pages, lists of figures, structured data, localisation, passthrough policy, `--strict`, `nav.adoc` and unlisted-page warnings, aliases and redirects, start and 404 pages, sitemap and `robots.txt`, edit links | None required; P5 and P8 recommended |
| 3 | Includes and speed | Include graph, incremental builds, dev server with live reload and overlay | None |
| 4 | Rich features | Book chunking with subtree rendering, lifecycle badges and reports, block MathML, term index, feeds, section-level search with deep links, external link checking; replace link post-processing with the resolver, then cross-page citations | The xref resolver; host capture; asset and index-anchor resolvers |
| 5 | Extensibility | Built-in and template-backed site macros (with links once upstream adds them); optionally a sandboxed plugin layer (WASM or Rhai) with Antora-style build events (`configLoaded`, `contentDiscovered`, `contentIndexed`, `navigationBuilt`, `pagesRendered`, `beforePublish`, `sitePublished`) | Links in generated content |

Phases 1 to 3 need nothing more from upstream. The most distinctive early demonstration is phase 2's validated reference graph (xrefs, citations, glossary terms and titled blocks), which works with acdc as it is.

---

## Appendix: PR #504 conversation

The comment from `upstream-issues/02-pr504-extensions-feedback.md` was posted on 2026-12-05. The maintainer answered on 2026-12-06 and asked what the asset and index-anchor resolvers are for; the follow-up answer was posted the same day. #504 was closed as superseded on 2026-12-09, and the maintainer is tracking the follow-ups. Draft 02 now records the status of each ask, a correction (generated list items could already link within the document), and the remaining asks in order:

1. The conversion-time xref resolver (promised).
2. Capture of default output on the render host.
3. A hyperlink variant in `InlineSpec` (accepted for later).
4. Asset and index-anchor resolvers.
5. Optionally, unknown inline-macro warnings.
