# Asguard: an AsciiDoc-native static site generator in Rust (plan v5)

v5 records the decisions from the design review of 2026-12-18. v1 is now defined as the replacement for Pelican on the author's own site (section 0), and the roadmap is a series of milestones toward that cutover (section 7). The plan uses the vocabulary in `GLOSSARY.md` (Page, Partial, Static File, Site File, Document, Alias, Redirect Rule, Draft, Unlisted, Collection, Taxonomy, Category, Tag, Listing, Feed, Series, Related Pages, Layout, Theme, Asset, Profile, Site Model, Output Folder, Word Count, Indexing, Term Index). Decisions that are hard to reverse are in `docs/adr/`.

Checked against acdc `main` at `bccfd58ff` (2026-12-24). That includes the extension API from the #504 split (#551, #553, #554, #565, #566), the parser memory work from #617, the conversion-time xref resolver (#649), and fixes for five of the six issues Asguard filed (#621–#623, #627, #629). The pin is now `a380ab974` (2026-12-29), which changes only Rust versions and dependencies. Phase 0 is done: see `spike/RESULTS.md`. Upstream issue drafts are in `upstream-issues/`; the #504 feedback and its status are in `02-pr504-extensions-feedback.md`. File and line references are to the acdc repository.

## Guiding idea

Most static site generators treat markup as a black box that turns into an HTML string. Asguard treats the **AsciiDoc document model as the site model**:

- Attributes become page and site metadata.
- The section tree becomes navigation.
- Anchors become a global, validated link graph.
- Macros become the extension system.
- Blocks and roles become semantic metadata. A titled figure, an `[abstract]`, a `[qanda]` list or a `[.deprecated]` section says what the content *is*, and the Site Model indexes it like a page.

Two principles follow:

- **Content stays portable AsciiDoc.** A page should still render acceptably in Asciidoctor, on GitHub and in editor previews. The SSG adds meaning through standard attributes, roles, conditionals and macros, never through new markup. Site-only features sit behind `ifdef::env-site[]`.
- **The build is a validator.** Links, citations, glossary references, includes, macros and attribute references are checked before anything is published, and every problem is reported at file and line.

The integration with acdc follows the same idea: **the parser describes the document, and the SSG decides site-level concerns**. acdc has a narrow caller interface on the input side (include providers). Asguard needs the matching one on the output side (render hooks, H1). acdc's extension API and the conversion-time xref resolver (#649) now provide most of it.

---

## 0. v1: replace Pelican on the author's site

The first user is the author's own site (a copy is in `refs/content/`, about 140 Pages; the `blueprint` theme is in `refs/blueprint/`). v1 is done when Asguard publishes that site instead of Pelican. The docs-site features (`nav.adoc`, book chunking, the Term Index, bibliography and glossary pages, lifecycle markers, localisation, MathML, the plugin layer and the dev server's overlay) come after v1.

### Content migration

A throwaway script in `tools/migrate-pelican/` rewrites the content on a branch of the site repository, while Pelican keeps publishing from `main` until cutover. Asguard has no Pelican compatibility mode.

- **Metadata:**
  - `:title:` becomes a `= Title` line.
  - `:date:` becomes `:page-pubdate:`, except on gig reviews, where it's the gig date and becomes `:page-gigdate:`. There `:created:` becomes `:page-pubdate:`, and the four published reviews keep their old URLs as Aliases.
  - `:created:` becomes `:page-draftdate:` on other Pages.
  - `:modified:` becomes a `:revdate:` attribute entry. A revision line would need an author line first.
  - `:slug:` becomes `:page-slug:`.
  - `:tags:` becomes `:page-tags:`.
  - `:category:` is dropped when it matches the folder, and becomes `:page-category:` otherwise.
  - `:summary:` and `:meta_description:` become `:description:`, the one description key.
  - `:series:` becomes `:page-series:`.
  - `:template: review` becomes `:page-layout: review`.
  - Theme keys get the `page-` prefix: `:artist:`, `:venue:`, `:rating:`, `:setlist:`, `:thumbnail:`, `:homepage:`, `:github:`, `:extra_css:`, `:schema:` and `:figure_numbers:`.
  - `:status: draft` becomes `:page-draft:`, and `:status: hidden` becomes `:page-unlisted:`.
  - The author comes from site config, not from a generated author line on every page.
- **Links and images:**
  - `link:{filename}x.adoc++[text]` becomes `xref:x.adoc[text]`.
  - `{static}/images/…` becomes the root-relative `/images/…`, checked against the Static Files.
  - `{slug}` inside paths becomes `{page-slug}`.
- **Includes:** the include sandbox is the Site Directory (the repository root, which holds `site.toml`), and the content stays in `content/`. So `opml2adoc.py` and the TOC plugin, which are in the repository, stay live includes. The two that read outside the repository (`simple-readability.css` and `update-eget.sh`) are copied into `includes/` as snapshots, and the two missing gig playlists are fixed or removed. v1 has no extra include roots, so builds are reproducible anywhere.
- **Raw HTML** in `pages/` (`cv.html`, `enumbers.html`) becomes AsciiDoc Pages: the `<title>` becomes the title, Pelican's slug of it becomes `:page-slug:`, and the `<body>` goes in a passthrough block. Pelican put these files into the theme, so they keep both the theme and their URLs (decided in #13).

### URLs and redirects

- **Every current URL is kept:**
  - posts at `/blog/{year}/{month}/{day}/{slug}/`;
  - Pages at `/pages/{slug}.html`;
  - Tags at `/tag/{slug}.html`;
  - Categories at Pelican's default `/category/{slug}.html`;
  - paginated Listings at `{name}{number}.html`, with an orphan threshold of 1.

  Clean URLs, if wanted, are a later change made with Aliases.
- **Slugs** come from the `slug` crate: transliterate (`Sigur Rós` becomes `sigur-ros`), lowercase, and turn every other run of characters into one `-`. It gives Pelican's slug for every Tag and Category on the site, so no existing URL changes. Asguard doesn't copy Pelican's rules for new values: `Node.js` becomes `node-js` where Pelican gives `nodejs` (`spike/RESULTS.md` §16). A Taxonomy value is identified by its slug. Its display name is its most common spelling, and differing spellings give a warning.
- **Redirect Rules** in `site.toml` have a status (301, 302 or 410) and an exact or prefix match. They are separate from Aliases, which belong to a Page. Their targets are validated. Chains are flattened to one hop with a warning, and loops are errors.
- **`.htaccess`** stays the site's own file, used as a template. Asguard replaces one marked block in it with the generated Aliases and Redirect Rules. The `ErrorDocument` lines are unchanged, and the 403, 404 and 410 pages stay Unlisted Pages. The built-in `404.html` is generated only when no Page fills that role.

### Listings, Feeds and menus

- **Listings** are declared explicitly in `site.toml`, on a Collection or Taxonomy, each with a URL pattern, a layout and optional pagination. For this site:
  - the paginated home page at `/` (10 per page);
  - the archive at `/blog/`;
  - year, month and day archives;
  - `/tags.html` and `/categories.html`;
  - one Listing per Tag and per Category.
- **Layouts** for a Listing are chosen by the most specific name: `tag-til.html`, then `tag.html`, then `taxonomy.html`.
- **Feeds** belong to Listings. This site has Atom and RSS with full content, at `feeds/all.{atom,rss}.xml` and, per Category, at `feeds/{slug}.{atom,rss}.xml`.
- **Sitemap:** URLs with `lastmod` from `revdate`, falling back to the publication date. There is no `priority` or `changefreq`, and no pre-compressed `.gz` files.
- **Menus** are named lists in `site.toml`. Each item has a `label`, an optional `icon` that the theme interprets, and a `target`: either a source path (validated and turned into a URL) or an external URL. `nav.adoc` remains the later, docs-site mechanism.

### Page data

- **Drafts** are indexed in every build and published only with `--profile draft`. An xref from a published Page to a Draft is an error. **Unlisted** Pages are built but left out of Listings, Feeds and navigation.
- **Series:** Pages sharing a `:page-series:` value, ordered by publication date, with `:page-series-order:` to override. The theme draws them from `site.pages`, with the previous and next Pages and the position; Asguard has no Series code (decided 2027-01-01, #31).
- **Related Pages:** other published Pages in the same Collection, ranked by shared Tags with newer first, up to a configurable count. Unlisted Pages and Drafts are never included.
- **Word Count:** words of published prose, after includes and conditionals. It includes paragraphs, lists, tables, quotes, admonitions, titles and captions, and excludes source, listing and literal blocks, passthroughs, comments and metadata. A word is a whitespace-separated token with a letter or digit. On the site's published posts that gives 43,435 words where `stats.csv` has 49,722 (`spike/RESULTS.md` §18). The same count drives reading time.
- **No stats feature, and no Python.** `site.pages` holds the Pages this build publishes, and `site.drafts` the Drafts it doesn't, so a listing can't leak a Draft by forgetting a filter. Each has its Word Count, dates as objects, title and URL. The site's `stats` layout computes the numbers with MiniJinja's built-in filters (`selectattr`, `groupby`, `sum`, `max`, and `namespace()` for running totals), plus at most a generic thousands-separator filter. It draws the four charts as inline SVG with a `charts.html.jinja` macro file in the theme; the hand-drawn look is an SVG filter and a web font. The page's prose and chart captions stay in `site_stats.adoc`, as Page attributes the layout reads. Every build recomputes the stats, so nothing generated is committed: `stats.sh`, `stats.csv`, `proc_stats.py`, `stats.adoc`, the plot scripts, `index_data.py`, `make_plots.sh` and the plot SVGs are retired. `asguard index --json` stays for external scripts, but the site doesn't use it.

### Profiles, theme and preview

- **Profiles** set attributes *and* override `site.toml` settings. `publish` sets the `https` site URL and turns on Feeds and the sitemap. Profiles combine (`--profile publish,draft`), and there is no separate "environment" concept.
- **Theme:** the first theme is a MiniJinja port of `blueprint`, kept with the site. A Theme folder must be inside the Site Directory, also once symlinks are followed, so the site builds from one clone. Until the cutover the port is done in `themes/blueprint/` in this repository (#10). Its own settings are the free-form `[extra]` table in `site.toml` (`site.extra`), and its Assets are copied to `output/theme/`. Its CSS needs `html_variant = "semantic"` (html5s markup). The embedded default theme comes after v1.
- **Dropped or deferred:** Typogrify is dropped. The icon sprite sheet is committed as a theme Asset. Theme assets are copied unchanged, with no bundling or fingerprinting in v1.
- **Preview:** `asguard serve` while writing. The local Apache vhost (`duncanlock.test`) checks the generated `.htaccess` block before cutover.

### Cutover gate

1. The set of URLs Asguard produces equals Pelican's output, plus or minus declared changes (`asguard check --previous` against the live sitemap).
2. There are no validation errors.
3. One page per layout passes a visual spot check.

There is no byte-for-byte HTML comparison.

### What v1 needs from acdc

Nothing more. The conversion-time xref resolver (#649) maps the migrated `{filename}` links to Pelican's URLs. It resolved all 24 on the site, including one inside an include (`spike/RESULTS.md` §15). With the resolver, v1 needs no extension registry, so parses use acdc's compact storage.

---

## 1. acdc as the foundation

[acdc](https://github.com/nlopes/acdc) is a Rust AsciiDoc parser and converter. The crates Asguard uses:

- **`acdc-parser`** 0.11.0 on crates.io, plus unreleased changes on `main` that are due as 0.12.0 (minimum Rust 1.88; the converters declare 1.99). It turns source into an AST read through typed handles (`DocumentRef`, `*Ref`, matched with `BlockKind` and `InlineKind`), with a preprocessor for includes, conditionals and attributes.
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
| Xrefs | `Options::builder().reference_resolver(...)` on the converter is called at conversion time for interdocument xrefs, and for local targets the document doesn't define. It returns a URL, link text or both; author-written text wins. The xref's location gives its include chain. It's set once per `Converter` and isn't told the current page. `relfileprefix` and `relfilesuffix` apply to file xrefs the resolver leaves alone. Reference normalizers rewrite targets at parse time, but need an extension registry |
| Highlighting | giallo (pure Rust), behind the `highlighting` feature, with one registry per process. Callouts, `highlight=` and `linenums`. `:highlight-css: class` or inline; `:highlight-style:` takes a theme or a light/dark pair such as `github-light,github-dark`. `:dark-mode: auto` makes code follow the reader's colour scheme, and printed code stays light. `giallo` or an empty value turns highlighting on; `none` or unset turns it off. Any other name (`rouge`) also turns it on, but warns once per document |
| Other | Front matter stripped into the `front-matter` attribute when `skip-front-matter` is set. `kbd:`, `btn:` and `menu:` with `experimental`. `[%collapsible]` as `<details>`. `[qanda]` as `<dl class="qanda">`. `SOURCE_DATE_EPOCH` for deterministic timestamps. Exported MathJax loader URL, config script and its CSP hash |
| Safety | Safe modes `Unsafe`, `Safe`, `Server` and `Secure`. **The library parser and converter default to `Secure`**, which turns includes into links and disables docinfo. Safe modes do not sanitise HTML: passthroughs emit raw HTML in every mode, as in Asciidoctor |

**Limits** (the include budget, include depth and nesting depths can be changed): 10 MiB of selected text per include; a 64 MiB total include budget per parse (`with_max_total_include_bytes`; repeated includes count each time); 10 MiB for remote responses; `indent=` up to 4096; tables up to 100 columns × 1,000 rows; include depth 64 (`max-include-depth`). Blocks nested more than 12 deep are a parse error, and inline markup more than 8 deep stays as text with a warning (`with_max_block_depth`, `with_max_inline_depth`).

### Constraints that shape the design

1. **Output-side hooks are partial.** Block renderers cover every block kind and the xref resolver covers cross-page links. There is no way for a renderer to capture default output as a string, no inline renderers, no entry point for rendering inlines on their own (U3), and no asset or index-anchor resolvers.
2. **Unregistered macros are paragraph text.** `pagelist::posts[]` is text unless registered. A misspelt block macro gives a located warning when `with_unknown_block_macro_warnings(true)` is set; a misspelt inline macro (`tga:widget[]`) gives none.
3. **Undefined attribute references warn only when asked.** With `attribute-missing=warn` (#621, fixed), each one is a located `MissingAttribute` warning. The default `skip` keeps them silently.
4. **Counters are not supported.** `{counter:name}` is removed with a warning.
5. **STEM is emitted as MathJax delimiters,** not MathML.
6. **Index-term anchors are counter-based** (`_indexterm_N`) and per document. The collected entries are crate-private.
7. **Generated content can't link out.** `InlineSpec`, the output of inline macros and generated blocks, links only within the same document. Upstream accepts link variants for later. `DocumentEditor::replace_source` can add links, but only in paragraphs, and those xrefs skip reference normalizers.
8. **No built-in multipage output, and no `sectlinks`.** Subtree rendering is the building block. Links between chunks still point at `#id`: the chunk keeps the whole document's catalog, so the resolver isn't consulted for them.
9. **Image reads bypass the include provider.** `:data-uri:` embeds any readable file (the MIME type comes from the extension alone), and SVG `opts=inline` reads files from anywhere in `Unsafe` mode.
10. **`docdir`, `docfile` and `user-home` expand to local paths** unless the caller asks otherwise. `with_conceal_paths(true)` (#622, fixed) hides them without changing include resolution, and a caller's `user-home` now wins in every safe mode.
11. **Include failures are structured.** `WarningKind::IncludeSource { target, error }` keeps the provider's error (#623, fixed).
12. **The HTML `Converter` is not `Send`** (it uses `Rc`): create one per thread. `ParseResult` is `Send + Sync`, so render threads can share it in an `Arc`; include providers, extension registrations, renderers and docinfo hooks are `Send + Sync` and shared.
13. **Extensions cost memory.** acdc's compact document storage (#617) is used only for parses without an extension registry. With a registry, even a single no-op normalizer, the peak for 14,000 pages is about 1,070 MiB instead of 631 MiB (1.7×). Rendering with a registry is no longer slower (2026-12-20). v1 needs no registry, so this matters only once site macros arrive.
14. **The API still changes.** The extension API merged on 2026-12-08 and 2026-12-09, and its registration calls and the parser `Options` type changed again on 2026-12-13. Pin a revision and run a compatibility build against `main` in CI.

### Upstream asks

| ID | Ask | Status | Draft |
|---|---|---|---|
| **H1** | Output-side hooks | **Mostly merged.** Done: renderers for every block kind, subtree rendering, normalizers, and the conversion-time xref resolver (URL and link text, #649). Open: capture of default output on the render host, asset and index-anchor resolvers | `02-pr504-extensions-feedback.md` |
| **P3** | Site macros as located nodes, with validation of unknown names | **Mostly merged.** Registered block and inline macros, deferred tree processors, unknown block-macro warnings. Open: links in generated content (accepted for later), unknown inline-macro warnings | same |
| P5 | Honour `attribute-missing=warn` in body text, with located warnings | **Fixed** (#637) | `04-parser-warn-undefined-attributes.md` (#621) |
| P8 | Route `data-uri` and inline SVG reads through a caller reader, or confine them to a configurable root | Recommended | `08-html-image-reads-bypass-include-loader.md` (#628) |
| P6 | Honour a caller's `user-home`, as Asciidoctor does, and allow concealing `docdir` and `docfile` for file input | **Fixed** (#636, #640) | `05-parser-conceal-local-paths.md` (#622) |
| P10 | Confine `docinfodir` in `Safe` and `Server` modes, as Asciidoctor does | **Fixed** (#635) | `09-html-docinfodir-not-confined.md` (#629) |
| P7 | Keep the provider's message in include warnings | **Fixed** (#644) | `06-parser-include-provider-error-message.md` (#623) |
| P9 | Document which `source-highlighter` values enable highlighting | **Fixed** (#632): `none` turns it off, and other highlighter names warn | `07-html-source-highlighter-values.md` (#627) |
| P2 | Separate the built-in include boundary from the base directory, and resolve symlinks | Optional; the site provider makes it unnecessary | not drafted |
| P4 | Publish the converter crates | Optional | not drafted |

H1 and P3 were one conversation on #504, posted 2026-12-05 and answered 2026-12-06; the work merged as #551, #553, #554, #565 and #566. #504 closed on 2026-12-09, with the remaining requests in the maintainer's own tracker. Drafts 04–09 (P5–P10) were filed as #621–#623 and #627–#629. All but #628 (P8) were fixed on 2026-12-18 and 2026-12-19.

---

## 2. Phase 0 results

The spike (`spike/`) checked what affects Asguard, not acdc's Asciidoctor compatibility, which acdc tests itself.

- **Readiness.** The existing 140-page site parses and renders with no errors and no acdc blockers. Findings are content work: 111 pages without a `= Title` (Pelican metadata), 18 skipped heading levels, 6 pages with missing or sandbox-refused includes, and 173 undefined attribute references (`{static}`, `{filename}`). With `attribute-missing=warn` (#621, fixed), acdc reports the 148 outside passthroughs, plus two names the readiness count didn't list (`{num_threads}`, `{content-goes-here}`).
- **Scale.** 14,140 pages (55 MiB), 8 threads, at `b83eab077` (after #617): about 2 s to parse while keeping every AST, and about 1.6 s to render with highlighting. Peak memory is 627 MiB without extensions and about 1,070 MiB with an extension registry, down from 1,740 and 2,090 MiB. Asguard always uses a registry, so 1,070 MiB is its figure. Keeping all ASTs is comfortably fine at this size. The owned Site Model (ADR 0001) keeps drop-and-reparse available for much larger sites.
- **Threading.** `ParseResult: Send + Sync` is confirmed, and one `Converter` per rayon thread works.
- **Upstream API churn.** The spike needed a one-line change for `main` at `c09d018db` (`Options` lost its lifetime parameter), and none for `b83eab077`, whose 110 commits include #617's storage rewrite. Readiness findings and the extension check are identical.
- **Extension API.** `spike/src/bin/extensions.rs` checks the pieces this plan relies on together: the include provider alongside extensions, a normalizer (inside includes too), a site macro with links, a theme wrapper on nested admonitions, and section rendering.
- **Include provider.** It works as designed: it records every read (including attributes-only files and missing optional ones) and refuses paths outside the root, symlinks included.
- **Hooks.** An October prototype offered every block to a hook and resolved xrefs. Overhead was within noise (282,800 declined calls on 14,000 pages). It informed the #504 feedback, and acdc's merged renderer API now covers the block half; the prototype is retired.
- **Still to do:** theme compatibility spot checks while building the default theme.

---

## 3. Architecture

A Cargo workspace at the repository root: **core** (Site Model, include provider, pipeline), **render** (acdc block renderers, MiniJinja templates, layouts) and **cli**. `spike/` stays frozen as a reference outside the workspace. The repository is public from the first commit, licensed `MIT OR Apache-2.0` like acdc.

### Build pipeline

1. **Discover.** Walk the content tree, in path order. Files prefixed with `_` or in a Partial folder (`partials/`, or as configured) are include-only; `static`, `partials` and `ignore` patterns in `site.toml` classify the rest (`docs/content-folder.md`).
2. **Parse** in parallel with rayon, one result per page, with the site's extension `Registry` in the parser options only when the site has site macros (none in v1), each with its own site include provider, with unknown block-macro warnings on.
3. **Indexing.** Build the Site Model, which owns its data (ADR 0001), from each Document's references (including discrete headings), TOC entries, header attributes, summaries, index terms, bibliography and glossary entries, titled blocks, lifecycle markers, external URLs, image targets, site macros, Word Counts and Related Pages. Drafts are indexed too. Store each Page's include set. Parse `nav.adoc` files.
4. **Resolve.** Compute output URLs, register page aliases, and validate xrefs, navigation entries, local file links and image targets against the Site Model.
5. **Render.** Convert each AST in embedded mode with a per-thread `Converter` and the SSG's block renderers, which read the Site Model for macro output and template overrides, and with the site's reference resolver, which reads the Site Model for cross-page URLs and link text. Book pages are split with subtree rendering. Then apply layouts: MiniJinja templates from the site's `templates/`, then the Theme's (`docs/layouts.md`).
6. **Emit** pages, feeds, the search index, the term index, redirects, a 404 page, and (with a site URL) the sitemap and `robots.txt`.

Indexing before rendering is the key decision: every page knows every other page's titles, anchors and attributes before any HTML is written. Rendering reads the Site Model and never modifies Documents.

### Parser and converter configuration

The library defaults (`Secure`) are wrong for an SSG, so every setting is explicit:

| Setting | Value | Why |
|---|---|---|
| Parser safe mode | `Unsafe` with the site include provider | Includes resolve relative to the containing file, as in Asciidoctor; the provider enforces the sandbox |
| Converter safe mode | `Unsafe` | `Safe` would confine inline SVG to the page's own folder, which breaks shared image folders. Indexing validates image targets instead (section 4, "Images and assets") |
| `with_attributes` (locked) | `env=site`, `env-site`, `site-gen=asguard`, `site-gen-asguard`, `site-title`, `site-url`, the built-in page attributes, `experimental`, `skip-front-matter` (when migrating), `data-uri!` (unless the site enables embedding), `docinfodir`, CLI `-a` values, profile attributes | Documents cannot override these |
| `with_defaults` | Site config, language labels, per-directory `_attributes.adoc`, `source-highlighter=giallo`, `highlight-css=class`, `highlight-style`, `docinfo=shared` | Documents can override these |
| `allow-uri-read` | Only when the site enables remote includes | A document cannot grant itself this |
| Compatibility mode | `CompatibilityMode::Asciidoctor`, set explicitly | Stable parsing if the upstream default changes |
| `with_unknown_block_macro_warnings` | `true` | A misspelt block macro is a located warning, promoted to an error |
| Extension registry | Site macros and tree processors, when the site has any (none in v1); shared across threads | Set with `with_extension_registry`, so `parse_file` runs them. Without one, parses use compact storage |
| `attribute-missing` | `warn` (a default, so a document can choose `skip`) | Located `MissingAttribute` warnings, promoted to errors by `--strict` |
| `with_conceal_paths` | `true` | `docdir`, `docfile` and `user-home` don't leak the build machine's paths into output |
| Converter `reference_resolver` | The site's resolver over the Site Model | Cross-page URLs and empty link text. Set per `Converter`, with the current page in a thread-local (or a `Converter` per page: 3.4 µs) |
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
  | Last revised | `revdate` (`:revdate:` or the revision line) | "Last updated", feed `<updated>`, `dateModified` |

  `revdate` never drives URLs, so a typo fix doesn't move a post. Dates out of order produce a warning. `revnumber` labels versioned docs, and `revremark` becomes a "what changed" note.
- **Migration.** `skip-front-matter` strips YAML front matter into the `front-matter` attribute for serde. Replace deprecated `toc2` with `:toc: left`.

### Page summaries — *acdc*

Listings, search and `<meta name="description">` take the first of these that exists:

1. `:description:`;
2. an `[abstract]` block;
3. the preamble's top-level blocks, as many as fit in the site's `summary-words` budget (default 140, like Pelican), but always up to and including the first paragraph;
4. if there's no preamble, the first section's blocks, without its heading, chosen the same way.

Summaries render through the normal pipeline with subtree rendering. Then an HTML rewrite removes the footnotes `<div>` and `id` attributes, and points `#` links at the Page's URL. `InlineTextTransform` gives the plain-text form. Feeds carry full content (`RSS_FEED_SUMMARY_ONLY = False`). See `spike/RESULTS.md` §14.

### Page titles — *acdc*

A Page's title is plain text: `InlineTextTransform` with `rendered()` and `decode_char_refs(true)`, over the title and, if acdc split one off at the last `: `, `: ` plus the subtitle. Templates escape it. On the author's site it matches acdc's heading HTML for every page. acdc has no entry point for rendering inlines on their own, so title HTML (with `code` or emphasis) waits for one ([U3](issues/upstream/U3-ask-inline-html.md)). Until then, the fallback is to render a one-line document of the title and its header attributes, and take its `<h1>`.

### Layered attributes — *acdc*

Site config, then language defaults, then per-directory `_attributes.adoc`, then soft-set CLI `-a name=value@`, then the document header, then CLI `-a`. The first four go in `with_defaults` and the CLI in `with_attributes`. Per-directory files are parsed once per folder, with the layers above in effect, and all their attribute entries lifted into the defaults. Attribute references give site-wide variables with no shortcode syntax, and a `url-*` convention keeps external URLs in one place.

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
- **Sandbox refusals** are reported at the include line with the provider's reason, which acdc keeps in `WarningKind::IncludeSource` (P7, fixed). acdc's own warning text still leaves the reason out.
- **Remote includes:** without `allow-uri-read`, acdc doesn't ask the provider for a URL. It warns at the include line.
- **Remote includes** stay off unless enabled. Then an allowlist of hosts applies, the caller sets `allow-uri-read`, and the provider fetches with the SSG's own HTTP client.
- **Fallback** if the provider ever proves unsuitable: `Safe` mode with `with_base_dir(site_root)`, with root-relative entry includes and no symlink checks (P2 would fix both).

Keep each selection under 10 MiB and each page under the include budget. Error messages for the size limits suggest `tag=` or `lines=` and name the `site.toml` key for the budget.

### Conditionals as build profiles — *acdc*

`--profile draft` sets `draft`, and `ifdef::draft[]` content appears only in preview builds. The same mechanism handles product editions. A Profile can also override `site.toml` settings (section 0), and Profiles combine. Profile attributes are part of every Page's build key.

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

- **URL style** in `site.toml`: `indexify` (default, `guide/install/`), `html` or `drop`, with a URL pattern per Collection and Listing. `index.adoc` maps to its folder. The author's site keeps Pelican's URLs (section 0).
- **Page aliases.** `:page-aliases: setup.adoc, guide/getting-started.adoc` claims old source paths, and entries starting with `/` claim old URLs. Each gets a redirect, and xrefs to old paths still resolve. Duplicate or colliding aliases are errors.
- **Redirect Rules** cover redirects not tied to a Page: 301, 302 or 410, exact or prefix (section 0). Chains are flattened.
- **Redirect output** via `redirect_facility`: `static` (meta refresh, default), `netlify`, `gitlab`, `nginx` or `httpd`. For `httpd`, Asguard can replace a marked block inside the site's own `.htaccess`.
- **Start page, 404 and crawlers.** `start_page` redirects the root when there's no `index.adoc`. `404.html` uses root-relative assets. The sitemap and `robots.txt` are written only with an absolute site URL.

### Collections and permalinks — *SSG*

```toml
[collections.blog]
folder = "posts"          # in the Content Folder, at any depth
permalink = "/blog/{year}/{month}/{day}/{slug}/"
sort = "pubdate"          # or "draftdate", "revdate"; newest first
feed = true               # #23
archives = ["year", "month"]   # #22
```

- A Collection is every Page under its `folder`. The folder and the URL prefix are separate settings, because the author's posts are in `posts/` and their URLs start `/blog/`. Folders can't overlap, and Profiles can't set Collections (decided in #19).

- Placeholders: `{slug}` (`:page-slug:` or the file name), `{year}`, `{month}` and `{day}` (from the publication date), `{collection}`, `{folder}` (the folder below the Collection's), and `{<name>}` for any `page-<name>` attribute.
- The publication date is `:page-pubdate:`, or a Jekyll-style date prefix on the file name, which isn't part of the default slug. A Draft without either uses `:page-draftdate:`, so its preview URL is its permalink. Without any, a dated pattern is an `undated-page` error. The day is taken in the offset the date is written with, as Pelican did, so `2024-01-04 00:32:59+00:00` is the 4th. A date without an offset is in the site `timezone` (decided in #13).
- Authors still write `xref:blog/my-post.adoc[]`; it is validated against the source and rendered with the permalink.
- Two sources producing one URL is an error that names both. Listings (indexes, archives and Taxonomy pages) are declared explicitly, each with a URL pattern, layout, optional pagination and optional Feed (section 0).
- `asguard check --previous <sitemap>` reports URLs in the published sitemap that nothing produces any more, so a date or slug change without an alias is caught.

### "Edit this page" — *SSG*

For a git checkout, derive `page-edit-url` from the remote (GitHub, GitLab, Codeberg/Forgejo and Bitbucket built in). `edit_url` in `site.toml` overrides it with `{web_url}`, `{refname}`, `{refhash}` and `{path}`. During `serve` it points at the local file.

### Cross-page xrefs — *acdc (validation and URLs), H1 (link text)*

- **Validation** is a Site Model lookup during Indexing, with errors at file and line, even inside includes.
- **URLs.** The converter's reference resolver (#649) resolves the target against the file the xref is written in: the page, or the last file in `include_chain()`. It looks the result up in the Site Model and returns the target's real URL, applying page aliases. No target rewriting, `relfileprefix` or `relfilesuffix` is needed.
- **Link text.** The same resolver fills empty link text with the target's title or reftext from the Site Model. Author-written text always wins. Applying `:xrefstyle:` across pages is the resolver's job too.

### Book doctype and chunking — *acdc, H1 (cross-chunk links)*

Split `:doctype: book` by chapter or part with previous/next navigation, using `convert_subtree_to_writer` with `Subtree::Section`: numbers, earlier attribute entries and footnote numbers match the whole book, and each chunk defines only the footnotes it uses. In-book anchors that are in another chunk still render as `href="#id"`: each chunk keeps the whole book's catalog, so the resolver isn't consulted. Post-process them against the index's anchor-to-chapter map, or ask upstream for a resolver hook for subtrees. `[preface]`, `[appendix]`, `[glossary]`, `[bibliography]` and `[colophon]` get dedicated templates, and `[partintro]` becomes a part's landing page.

### Site-wide term index — *acdc (collection), H1 (anchors)*

`((term))` and `(((primary, secondary, tertiary)))` are index-term nodes with `see` / `see also`. The SSG sorts labels by their plain text, picks a stable anchor for each occurrence through an index-anchor hook, and generates an A–Z page linking to exact positions across the site. acdc's per-document `:acdc-index:` catalog stays off.

### Bibliography and glossary — *acdc (collection), H1 (cross-page citations)*

- Bibliography entries (`[[[knuth84,Knuth 1984]]]`) are in the reference catalog. A shared `references.adoc` can be cited from any page. Citations are validated, and the bibliography page lists backlinks.
- A plain `<<knuth84>>` on a page without that anchor reaches the reference resolver, which is also called for **local targets the page doesn't define**. The resolver points it at the bibliography page and supplies the label.
- `[glossary]` description lists from every page merge into one alphabetised glossary page, with stable anchors. A term defined twice with different text is a warning. Terms aren't auto-linked.

### Figures, tables and examples — *acdc*

Titled blocks with IDs and numbered captions are indexed with their label, number, title, page and anchor. That gives site-wide lists of figures, tables and examples, deep links from search results to a specific example, and validated cross-page xrefs with `xrefstyle` ("Figure 3"). acdc's `list-of::` extension (merged, `lists` feature) does single-page lists; it uses hard breaks on purpose, to match asciidoctor-lists.

### Source blocks — *acdc*

Enable `highlighting` and default `source-highlighter` to `giallo`. Since #632, any other name, such as `rouge`, still highlights with giallo but warns once per document, so `rouge` would warn on every page. Pages that must also build with Asciidoctor can set `rouge` themselves, behind `ifndef::env-site[]`. `none` or unsetting it turns highlighting off. Use `:highlight-css: class` so themes control colours, and have the SSG write `acdc-highlight.css` into the Output Folder, regenerated with the HTML. The stylesheet is made from the site's attributes, and class names differ between styles, so `highlight-style` is set site-wide; a Page with another style gets a warning. acdc doesn't expose the CSS, so Asguard takes it from the head of an empty standalone conversion (upstream draft 15). A light/dark `highlight-style` pair with `:dark-mode: auto` follows the reader's colour scheme. No client-side JavaScript is needed.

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
  | `site` | Read-only Site Model access (`site.pages`, the published Pages, and `site.drafts`, the Drafts this build doesn't publish) and `site.keys` (analytics, search and verification IDs) |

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

- **Built-in site macros** such as `pagelist::posts[limit=5,sort=pubdate]`, `children::[]`, `related::[]` and `tags::[]`, in Rust against the Site Model.
- **Template-backed macros**: `related::` maps to `templates/macros/related.html`.
- Prefer built-in AsciiDoc: `video::abc123[youtube]` is standard, so a privacy-friendly embed is a `video` override, not a new macro. `kbd:`, `btn:` and `menu:` work with `experimental`, which the site sets.
- Site macros use acdc's registered macros: a block macro returns a block or defers to a tree processor that sees the whole document. Unknown block-macro names are located warnings. Links in generated content (`pagelist::`, `tag:`) are accepted upstream for later; until then, a site macro defers, and its tree processor calls `replace_placeholder` with a paragraph and then `replace_source` with link markup. The result is one paragraph, not a list. Normalizers don't see those xrefs, but the reference resolver does at conversion time, so the macro can write source paths. Macros that need a real list of links use post-processing. Unknown inline-macro names need an SSG lint pass. Wrap site macros in `ifdef::env-site[]` for pages that must read well elsewhere.
- **Not supported:** counters. Use ordered lists or explicit numbers.

### Images and assets — *acdc, SSG, H1*

acdc renders `imagesdir`, numbered figure captions, `link=` and sizing. The asset stage copies, fingerprints and optionally makes responsive variants. `srcset` and `<picture>` markup is a block renderer for `BlockContext::Image`, possible now. Fingerprinted URLs everywhere else (inline images, posters) need the asset resolver asked for upstream; until then, post-process `src`.

Because image reads bypass the include provider (P8), the site locks `data-uri!` by default, and Indexing resolves every image target with `opts=inline` (and every image target, if a site enables `data-uri`) the way acdc will. A target outside the site root is a build error. The same pass records images as page dependencies.

### Head and footer content — *SSG*

Embedded output omits docinfo, so the SSG reads docinfo files itself: `docinfo.html`, `docinfo-header.html` and `docinfo-footer.html` from the site's locked `docinfodir` (`:docinfo: shared`, the default), and `<docname>-docinfo*.html` next to a page (`private`), which discovery classes as Partials. It applies attribute substitution following `docinfosubs`, and the layout places them in the head, after `<body>` and before `</body>` (`docs/layouts.md`). A site can also emit a Content Security Policy, using acdc's exported MathJax config hash.

### External link checking — *acdc + SSG, opt-in*

`link:` macros, autolinks and `mailto:` are AST nodes with locations. `asguard check --external` checks them with a per-URL cache and per-host rate limits, outside the normal build.

### The build as a validator — *acdc, SSG, P5*

| Check | Mechanism | Severity |
|---|---|---|
| Xrefs to pages, sections, discrete headings, blocks and anchors | Site Model lookup | Error |
| Citations and glossary links | Site Model | Error |
| Links from published Pages to Drafts | Site Model | Error |
| Redirect Rules | Targets exist; chains flattened (warning); loops | Error |
| Menu targets | Source paths resolve | Error |
| Taxonomy spellings | Values sharing a slug but spelt differently | Warning |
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
| Site macros | Unknown block-macro warnings (acdc), required attributes (Site Model), unknown inline-macro names (SSG lint) | Error |
| Lifecycle markers | Declared roles and attributes | Warning |
| Recovered content | `ParseResult::source_recovery()` | Error in strict builds |
| Other acdc warnings | Structured warnings | Warning |
| Undefined attribute references | acdc's located `MissingAttribute` warnings, with `attribute-missing=warn` (P5, #637) | Error in strict builds |
| Local paths in output | Output containing the site root or home path. `with_conceal_paths` and `user-home` (P6) should prevent this; the check catches a leak | Error |
| Recommended practices | `acdc-lint` (git dependency) | Warning |
| External links | `asguard check --external` | Warning, opt-in |

Everything reports through miette with file, line and include chain, or as one JSON object per diagnostic with `--log-format json`. `asguard check` runs all checks without writing output. `--failure-level error|warn|none` (or `failure_level` in `site.toml`) decides when the exit status is non-zero; output is written either way. `--strict` promotes recovered content and undefined attributes to errors.

### Passthrough policy — *SSG*

acdc's safe modes don't sanitise HTML, and passthroughs emit raw HTML, including `<script>`. `site.toml` chooses `allow` (default), `deny` (a passthrough is a build error, found during Indexing) or `sanitize` (page HTML goes through an allowlist sanitiser before layouts, so theme markup is unaffected).

---

## 5. Rendering

acdc's Asciidoctor-compatible HTML stays the renderer, always in embedded mode, so existing Asciidoctor themes mostly work. Layouts use MiniJinja, and a default theme is embedded with `rust-embed`, so `build` works with nothing but content.

### H1 status

| Need | Status on `main` |
|---|---|
| Block overrides for every block kind, nested blocks included | **Done.** `BlockRenderer::with_contexts`, `render_children`, re-entrant dispatch |
| Default output both streamed (to wrap) and as a string (for `{{ default }}`) | **Streamed: done** (`Next::render`). **String: open.** acdc captures output internally (`CaptureOutput`), but the render host doesn't expose it |
| Conversion-time xref resolution (URL and link text) for inter-document targets and local targets the page doesn't define | **Done** (#649). `Options::builder().reference_resolver` |
| Links in generated content | **Accepted for later.** List items with same-document links work, and `replace_source` adds any link to a paragraph |
| Subtree rendering for book chunking | **Done.** `convert_subtree_to_writer` / `convert_subtree_to_string` |
| Asset and index-anchor resolvers | **Asked**; the follow-up on #504 explains both. Not blocking |
| Low overhead when nothing is registered | **Done.** Undeclared blocks skip dispatch; without renderers it's one `Option` check |

The template engine stays outside acdc: acdc only sees renderer traits.

### Before the remaining H1 pieces

| Feature | Interim approach |
|---|---|
| Links between book chunks | Post-process `href="#id"`: the resolver isn't consulted for targets in the book's own catalog |
| `{{ default }}` in templates | Render the template around a sentinel and write the halves around `Next::render` |
| Links from site macros | `replace_source` with link markup in a paragraph; post-process for lists |
| Asset fingerprinting outside image blocks | Post-process `src` |
| Inline STEM | MathJax; block STEM can use MathML through a renderer now |
| Term index anchors | Read acdc's `_indexterm_N` order, or post-process the anchors |

All interim code lives in one `postprocess` module, removed piece by piece as upstream lands each resolver.


---

## 6. Packaging and developer experience

- **Targets:** `x86_64-unknown-linux-musl` for now; `aarch64-unknown-linux-musl` later. Upstream release binaries are glibc 2.28+. Checks run locally, and the GitHub workflows only by hand.
- **Rust:** 1.99 minimum. `acdc-parser` declares 1.88; the converter crates declare 1.99 since nlopes/acdc#720 (which closed our #714). Before that they declared nothing and needed 1.98. CI checks 1.99.
- **One C dependency, with highlighting.** acdc's parser is pure Rust, but acdc turns on giallo's `dump` feature, which decompresses the bundled grammars with the C zstd library (`zstd-sys`). The musl builds therefore need a musl C compiler (`musl-tools`); `--no-default-features` builds with no C. Remote includes go through the provider with the SSG's rustls HTTP client, rather than acdc's `network` feature.
- **Features:** remote includes and diagram rendering behind Cargo features; forward `highlighting`.
- **Dependencies:** all acdc crates from one pinned git revision. Parser 0.12.0 will put the typed read API on crates.io, but the converters are unpublished and must use the same parser, so the pin stays until they are published (P4). CI also builds against acdc `main`.
- **Dev server:** axum and `notify`, with WebSocket live reload driven by the include graph, and the provider's in-memory overlay for unsaved content.
- **Errors:** miette with acdc's located warnings and `source_location`, which trace include chains. Provider and renderer warnings take the same path. Include diagnostics point at the exact source column. Read warnings from the parse result, not logs.

---

## 7. Roadmap

Phase 0 (the spike) is done. v1 is four milestones, each shown working on the author's site; the docs-site features follow.

| Milestone | Contents | Upstream |
|---|---|---|
| **M1: every Page renders** | Workspace and acdc pin, explicit parser and converter configuration, site include provider and include budget, header metadata, attribute cascade, built-in attributes, embedded conversion, the `blueprint` port in MiniJinja, class-CSS highlighting, docinfo in layouts, failure level and JSON logs, the migration script run on a branch | None |
| **M2: Site Model and validation** | Indexing into an owned Site Model (Drafts included), Static Files, xref, image and include validation, `asguard check`, the reference resolver for URLs, unknown-macro warnings, Word Count, `asguard index --json`, `--strict`, undefined-attribute warnings | None (#649 and #621 have landed); P8 recommended |
| **M3: Collection and Listings** | Blog permalinks, Pelican-compatible slugs, Categories and Tags, declared Listings with pagination, Feeds (Atom and RSS), Series, Related Pages, menus, sidebar TOC data, Open Graph, reading time, the `stats` layout, sitemap, Profiles with setting overrides | None |
| **M4: redirects and cutover** | Aliases, Redirect Rules, the `.htaccess` block, chain flattening, `asguard check --previous` against the live sitemap, preview on the local Apache vhost, the cutover gate (section 0) | None |

After v1, in rough order:

| Phase | Contents | Upstream |
|---|---|---|
| Speed | Include graph, incremental builds, dev server with live reload and overlay | None |
| Docs sites | Theme overrides with block renderers and the template `node` model, `nav.adoc` and unlisted-Page warnings, glossary and bibliography pages, lists of figures, structured data, localisation, passthrough policy, edit links, the embedded default theme | None (the xref resolver landed as #649) |
| Rich features | Book chunking, lifecycle badges and reports, block MathML, Term Index, section-level search, external link checking, cross-page citations | Host capture; asset and index-anchor resolvers |
| Extensibility | Built-in and template-backed site macros (with links once upstream adds them); optionally a sandboxed plugin layer with Antora-style build events | Links in generated content |

v1 needs nothing more from upstream. Its most distinctive feature is still the validated reference graph, now proven on a real site at cutover.

---

## Appendix: PR #504 conversation

The comment from `upstream-issues/02-pr504-extensions-feedback.md` was posted on 2026-12-05. The maintainer answered on 2026-12-06 and asked what the asset and index-anchor resolvers are for; the follow-up answer was posted the same day. #504 was closed as superseded on 2026-12-09, and the maintainer is tracking the follow-ups. Draft 02 now records the status of each ask, a correction (generated list items could already link within the document), and the remaining asks in order:

1. The conversion-time xref resolver. **Landed as #649 on 2026-12-19.**
2. Capture of default output on the render host.
3. A hyperlink variant in `InlineSpec` (accepted for later).
4. Asset and index-anchor resolvers.
5. Optionally, unknown inline-macro warnings.
