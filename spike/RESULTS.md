# Phase 0 results

acdc: `refs/acdc` at `7d533021` (2026-10-14), parser 0.11.0, on the local branch
`asguard-render-hooks-spike` (the hooks prototype is committed there as
`d8e2dbdaa`; `refs/acdc` itself is now on `main`, see section 9). Machine: 8 threads, Rust 1.98.1.
Spike: `spike/` (run `cargo build --release`, then `target/release/asguard-spike`).
Since 2026-12-05 it builds against `refs/acdc` on `main`, without the hooks
commands (section 9). Last rechecked at `b83eab077` (2026-12-18, section 12).

Sections 1–6 are the October results. Section 7 rechecks them against upstream
`main` at `7921d373` (2026-12-03), and the notes marked **Update** mark findings
that have changed since.

## 1. `ParseResult: Send` — confirmed

A compile-time assertion in `src/main.rs` passes, and the scale test collects
parsed documents from rayon worker threads. Parsing in parallel and keeping the
ASTs for the index pass works without re-parsing. (`Processor` is still not
`Send`; the spike creates one per thread with `map_init`.)

## 2. Content readiness — no acdc blockers

`asguard-spike readiness content` over the existing Pelican site (140 pages):

| Result | Count | Cause |
|---|---|---|
| Parse or render errors | 0 | |
| Pages with recovered content | 6 | Missing or refused includes (below) |
| Section levels out of sequence | 18 | Content: skipped heading levels |
| Unresolved in-page references | 5 | Content: links to the Pelican theme's comments anchor, and conversion leftovers |
| Pages with no `= Title` | 111 | Pelican `:title:` metadata, to be converted |
| Unresolved attribute references in output | 173 | `{static}` 152, `{filename}` 20, `{fn-subl}` 1 (used before it is defined) |

Include problems: 2 missing files (gig playlists not in `includes/`), and
4 includes **refused by the sandbox** because they read files outside the site:
`../../../opml2adoc.py`, `../../../plugins/extract_asciidoc_toc/...`,
`/home/duncan/Projects/dillo-reader-mode-css/simple-readability.css` and
`/home/duncan/bin/update-eget.sh`. The plain acdc CLI reads these silently.

acdc gives no warning for the 173 undefined attribute references: they pass
through as literal text such as `src="{static}/images/pages/404-error.png"`.
This is the strongest evidence for P5.

## 3. Scale

Corpus: the site's text files copied 100 times (`make-corpus`): 14,000 pages,
54.5 MiB of AsciiDoc.

| Measure | Result |
|---|---|
| Parallel parse, keeping every AST | 2.2–5.7 s (about 2,500–6,500 pages/s; the first run includes cold file reads) |
| Peak memory with every AST kept | 1.76 GiB, about 32× the source size (about 126 KiB per page) |
| Render, highlighting off | 0.46 s |
| Render, highlighting on (acdc as released) | 80 s |
| Render, highlighting on, syntect sets cached (patch below) | 3.8 s |

Findings:

- **Memory.** Keeping every AST costs about 32× the source. A 14,000-page site
  fits in 2 GiB, but the plan's "drop the ASTs and re-parse" fallback is worth
  having for larger sites or small CI machines. An owned index (titles, IDs,
  links) would be a small fraction of this.
- **Update:** upstream replaced syntect with giallo, which loads its grammars
  once per process. The caching patch and its upstream issue are retired; see
  section 7 for the new figures.
- **Highlighting dominated rendering (99.4%).** acdc's HTML converter
  deserialises syntect's bundled syntaxes (`SyntaxSet::load_defaults_newlines()`)
  for every source block, and its themes (`ThemeSet::load_defaults()`) on every
  highlight call. Caching both in `LazyLock` statics (a 16-line change in
  `converters/html/src/syntax.rs`, uncommitted on the spike branch) makes
  rendering 21× faster with identical output. This is a good first upstream
  contribution.
- `source-highlighter` turns highlighting on whatever its value, including
  `none`, so the SSG must leave the attribute unset to disable highlighting.

## 4. Site include provider — works as planned

`asguard-spike sandbox spike/fixtures/sandbox/site spike/fixtures/sandbox/site/main.adoc`:

| Include | Outcome |
|---|---|
| `partials/ok.adoc` | Loaded |
| `partials/attrs.adoc` (attributes only, no output) | Loaded and recorded |
| `../outside.adoc` | Denied |
| `partials/link.adoc` (symlink to a file outside the root) | Denied |
| `partials/missing.adoc[opts=optional]` | Recorded as NotFound, no warning |
| `partials/also-missing.adoc` | NotFound, with a warning |

The provider sees every include read, including ones that produce no AST nodes
and missing optional files, so it is enough for the include graph. Gap: acdc
reports a refused include as a generic "include file not readable" warning and
drops the provider's message, so the SSG should report sandbox refusals from its
own records.

## 5. What `Unsafe` mode enables besides includes

| Behaviour | Modes | Risk for Asguard | Mitigation |
|---|---|---|---|
| Includes resolve without confinement | Unsafe | Handled: the provider sees the final path | Site include provider |
| `{user-home}`, `{docdir}`, `{docfile}` expand to absolute local paths | Unsafe and Safe (concealed from Server up) | A page can publish the builder's home and source paths. The caller cannot override these attributes; `-a docdir=...` is silently ignored | Fail the build when output contains the site root or home path, or ask upstream for a "conceal paths" option independent of safe mode (new ask) |
| Docinfo files read from `docinfodir`, which a document can set to any directory | Below Secure | Reads `docinfo.html` and similar fixed names from anywhere, outside the provider | Set `docinfodir` with `with_attributes` so documents can't change it, or read docinfo in the SSG |
| Custom stylesheet read from `stylesdir` | Standalone (non-embedded) output only | None: Asguard renders embedded | None needed |
| Terminal previews (`terminal` feature) | Below Server | None: feature not enabled | Keep the feature off |
| **New on `7921d373`:** `:data-uri:` embeds image files as base64 | Below Secure; unconfined in Unsafe | A page can embed any readable file, not only images (tested with `../outside.txt` and `/etc/hostname`). The read bypasses the include provider | Lock `data-uri!` with `with_attributes` unless the site enables it |
| **New on `7921d373`:** SVG images with `opts=inline` are read and inlined | Below Secure; confined to the page's directory from Safe up | A page can inline an SVG from anywhere on disk. No attribute turns this off | Converter `Safe` mode (too strict for shared image folders), or upstream draft 08 |

~~Not found: acdc does not read image files (no `data-uri` embedding), so images
need no extra confinement.~~ **Update:** no longer true on `7921d373`; see the
two new rows above and `upstream-issues/08-html-image-reads-bypass-include-loader.md`.

Using `Server` mode instead would conceal the paths but brings back the
include-resolution trade-off (entry includes resolve from the base directory),
so the plan's `Unsafe` + provider choice stands, with the path check added.

## 6. H1 render hooks prototype — works, negligible overhead

**Update:** upstream PR #504 ("add an extensions mechanism") now covers most of
this, and the prototype can't be rebased onto `main`. See section 7.

Implemented on the `asguard-render-hooks-spike` branch of `refs/acdc`
(committed there as `d8e2dbdaa` on 2026-12-05), and used from
`spike/src/site_hooks.rs`. That module and the `hooks` and `hook-overhead`
commands were removed when `spike/` was ported to `main` (section 9). The
commands below no longer exist. `spike/fixtures/hooks/` is kept as a record.

### What changed in acdc

| File | Change |
|---|---|
| `converters/core/src/visitor.rs` | New `Visitor::intercept_block` (default: decline) |
| `converters/core/src/document_attributes.rs` | `TraversalContext::visit_block` offers each block (except attribute entries and comments) to `intercept_block` first; the old `match` becomes `dispatch_block`, which renders without interception |
| `converters/html/src/hooks.rs` (new) | `RenderHooks` (`render_block`, `resolve_xref`), `HookContext` (`write_html`, `render_default`, `render_default_to_string`, `attribute`), `ResolvedLink` |
| `converters/html/src/lib.rs` | `Processor::with_hooks(Arc<dyn RenderHooks>)`; the hooks are carried into each conversion |
| `converters/html/src/html_visitor.rs` | `intercept_block` calls `render_block` |
| `converters/html/src/inlines.rs` | `render_xref` calls `resolve_xref` for inter-document targets and for local IDs the document doesn't define |

About 110 changed lines in existing files plus the new 140-line `hooks.rs`.
acdc's 998 HTML and core tests still pass, and clippy (pedantic) is clean for
both crates. The block hook lives in the shared core dispatch, so other
backends (PDF, terminal) could reuse it.

### What it does (`asguard-spike hooks spike/fixtures/hooks/site`)

| Source | Output |
|---|---|
| `xref:guide/install.adoc[]` | `<a href="/guide/install/">Installing Widget</a>`: folder-style URL, link text from the target's title |
| `xref:guide/install.adoc#prereqs[]` | `<a href="/guide/install/#prereqs">Prerequisites</a>`: the section title fills empty link text (Antora leaves it empty) |
| `xref:guide/install.adoc#prereqs[the prerequisites]` | Explicit text kept |
| `<<knuth84>>` on a page without that ID | `<a href="/references/#knuth84">[Knuth 1984]</a>`: resolved from a shared bibliography page |
| `xref:nope.adoc[]` | Hook declines, so acdc's default `nope.html` is written; the index pass reports it |
| `NOTE:` admonition | Wrapped in `<div class="asguard-callout">` around acdc's own HTML, via `render_default_to_string` |
| Admonitions inside a list item, an AsciiDoc table cell and an example block | All three wrapped: nested blocks go through the same dispatch |

### Overhead (`asguard-spike hook-overhead spike/corpus`)

14,000 pages, highlighting off so it doesn't hide the cost, single-threaded,
best of 3, two separate runs:

| Variant | Run 1 | Run 2 |
|---|---|---|
| No hooks installed | 1.449 s | 1.510 s |
| Processor cloned per page, no hooks | 1.450 s | 1.518 s |
| Hooks that decline everything (282,800 block calls) | 1.484 s | 1.471 s |
| Site hooks (links and admonition wraps) | 1.514 s | 1.500 s |

The differences are within run-to-run noise (about 4%). Neither the per-block
virtual call nor cloning the processor per page is measurable. Output is
byte-identical in size when no hook acts.

### Design findings for the upstream proposal

1. **`resolve_xref` needs the reference's source file.** A relative target
   such as `../index.adoc` resolves against the file that contains the xref,
   which can be an include. The prototype works around this by cloning the
   `Processor` per page with page-specific hooks (free, as measured), but that
   breaks for xrefs inside included files from other folders. The upstream
   version should pass a request with the target, `local`, and the xref's
   resolved source file (acdc already tracks this for `source_location`).
2. **Streaming and string rendering both matter.** `render_default` streams;
   `render_default_to_string` is what a MiniJinja `{{ default }}` needs. The
   prototype builds the string with a capture sub-visitor that copies the
   visitor's substitution, section-style and section-title state; an upstream
   version should share one helper with acdc's existing capture code.
3. **The block hook belongs in core, not HTML.** Interception at
   `TraversalContext::visit_block` gives every backend the same seam; only the
   `HookContext` implementation is backend-specific.
4. **Validation stays separate.** When a hook declines, acdc writes its
   default output (`nope.html`) without a warning, so broken links must be
   reported by the SSG's index pass, as the plan already says.
5. **Docinfo is never produced in embedded mode** (`HtmlVisitor::new` uses
   `DocInfo::empty()`), so Asguard must read docinfo files itself.
6. Not yet prototyped: inline overrides, `resolve_asset`, `index_anchor`, and
   `convert_subtree` for book chunking.

## 7. Recheck against upstream `main` (2026-12-04)

Upstream `main` at `7921d373` (2026-12-03), 530 commits after `7d533021`:
`acdc-parser` 0.11.0 plus unreleased changes, and the converter crates at 0.2.0.
The ported spike was a scratch copy with the hooks code removed. It became
`spike/` itself on 2026-12-05 (section 9).

### Porting

Apart from the hooks code, the spike needed only two changes:

- `acdc_converters_html::Processor` is now `Converter`.
- `parsed.document().header` is now a method, `.header()`.

The include provider compiled unchanged, and the `ParseResult: Send`
assertion still passes. The rest of the parser API moved to typed reads
(`ParseResult::document()` returns a `DocumentRef`, and nodes are read through
`*Ref` handles and `BlockKind`/`InlineKind`), so the real index pass should be
written against that API. The concrete visitors are now crate-private.

### Readiness

Same results as section 2: 0 errors, 6 pages with recovered content, 18
section levels out of sequence, 5 unresolved references, and the same 173
literal attribute references (`{static}` 152, `{filename}` 20, `{fn-subl}` 1).
No new warning kinds appeared on this content.

### Scale

Same 14,000-page corpus, 8 threads, warm file cache, highlighting on:

| Measure | Oct (syntect, caching patch) | `7921d373` (giallo) |
|---|---|---|
| Parse, keeping every AST | 2.32 s | 1.82 s |
| Render | 3.43 s | 1.44 s |
| Peak memory | 1.78 GiB | 1.61 GiB |

### Upstream issue drafts

| Draft | Status |
|---|---|
| 01 syntect caching | Retired: giallo shares its registry per process |
| 02 render hooks, 03 macros as nodes | Retired in favour of `02-pr504-extensions-feedback.md`, review feedback on PR #504 |
| 04 `attribute-missing=warn` | Still valid. Include targets already honour the policy; body text doesn't |
| 05 conceal local paths | Still valid, unchanged |
| 06 include provider message | Still valid, unchanged |
| 07 `source-highlighter` values | Still valid, rewritten for giallo |
| 08 image reads (new) | `data-uri` and inline SVG bypass the include provider |

### PR #504 against H1

PR #504 (branch `nlopes-extension-foundation`, open, last updated 2026-12-03)
adds registered block and inline macros, block styles, tree processors with
checked edits, include processors, reference normalizers, native block
renderers, docinfo hooks and text postprocessors.

| H1 or P3 need | #504 |
|---|---|
| Wrap or replace a block's HTML | Yes, but HTML only offers paragraphs, listings and literal blocks to renderers. Admonition wrapping isn't possible |
| Xref URLs relative to the containing file | Yes, through reference normalizers, which receive the source location |
| Xref link text from the target's title | No: normalizers can only rewrite the target string |
| `<<id>>` resolved against other pages | Unclear: normalizers run before the parser knows whether the page defines the ID |
| Site macros with located attributes | Yes, as registered macros |
| Validate unknown macro names | No: unregistered macros stay text |
| Links in macro output | No: inline macros return text, bold, italic or a line break |

### Other new things Asguard can use

- `relfileprefix` and `relfilesuffix` now apply to file xrefs:
  `-a relfileprefix=/ -a relfilesuffix=/` renders `xref:guide/install.adoc[]`
  as `href="/guide/install/"`. Link text is still the path, so the link-text
  rewrite is still needed.
- New located warnings: `HeaderOnlyAttribute`, `AttributeNameNotNormalized`,
  `UnsetAttributeValue`, and a `toc2` deprecation.
- `max-attribute-value-size` as a caller attribute;
  `with_compatibility_mode` (pin `Asciidoctor`); `with_force_local_file_xrefs`
  for combined documents; `ParseResult::conditionals()`;
  `DocumentRef::header_location()`.
- HTML: `noheader`, `nofooter` and `nofootnotes` apply; `opts=nofollow` and
  `opts=noopener`; interactive checklists. Open PRs #536 (`sectanchors`) and
  #540 (`dark-mode=auto`) would suit a site theme. (Both merged later the same
  day; see section 8.)
- Release binaries now target glibc 2.28.

## 8. Second recheck: `main` at `cab87f88f` (2026-12-04, evening)

23 more commits on `main`, and PR #504 was rebased from `adb3d40c` to
`ee1462c94`.

### Porting, readiness and scale

- The ported spike builds against `cab87f88f` with no changes.
- Readiness on the real site: the same findings as at `7921d373`.
- Scale, with both builds run alternately three times: parse 1.94–2.01 s
  before and 1.96–2.21 s after; render 1.54–1.57 s before and 1.48–1.63 s
  after. That's the same within noise. Peak memory is unchanged at about
  1.6 GiB.

### Upstream drafts

| Draft | Status at `cab87f88f` |
|---|---|
| 04 `attribute-missing=warn` | Still valid, retested |
| 05, 06 | Still valid; the code they cite is unchanged |
| 07 `source-highlighter` values | Still valid, retested (20/20/20/20/0 spans). Line numbers updated. The new console changelog entry says "with `source-highlighter=giallo`", but `rouge` gives identical output |
| 08 image reads | Still valid, retested. Correction: a `.txt` file is embedded as `data:image/txt`, not `application/octet-stream`. The type comes from the extension alone |
| 02 #504 feedback | All five gaps unchanged at `ee1462c94`. Gap 3 now cites `list-of::` (below) |

### PR #504 and the extension branches

- #504 is still open (updated 2026-12-04). The rebase brought breaking edit-API
  changes: documents are read-only, edits go through `DocumentEditor`, and the
  owned tree is crate-private. Output hooks (renderers, docinfo hooks,
  postprocessors) can now target a backend family or one variant, such as
  `standard` or `semantic` HTML. Conversion now fails if the pipeline can't
  write all its output.
- Three example extensions are built on it: `nlopes-lists-extension`
  (`list-of::image[]` and so on, from asciidoctor-lists),
  `nlopes-terminal-extension` and `nlopes-diagram-extension` (PlantUML, Vega,
  Salt and others). `list-of::` is a useful model for Asguard's
  `pagelist::`: a deferred tree processor that builds links with
  `InlineSpec::Display`. It also confirms the limits: `Display` only links
  to elements of the same document, and the output is one paragraph with hard
  breaks, not a list.

### New on `main` that Asguard can use

- **`sectanchors`** (#536): an empty `<a class="anchor">` self-link on each
  heading; `sectanchors=after` puts it after the title. The plan said acdc
  already supported this. It didn't before this commit. **`sectlinks` is still
  not supported**: headings aren't wrapped in links.
- **`:dark-mode: auto`** (#540): standalone pages follow the reader's
  colour scheme. `highlight-style` takes a light/dark pair, such as
  `github-light,github-dark` (the default with `auto`). Inline highlighting uses
  CSS `light-dark()`, and class CSS uses `prefers-color-scheme`. Printed code
  stays light. With `linkcss`, the page links `asciidoctor-auto-mode.css`.
  Asciidoctor has no equivalent. Embedded output with inline highlighting
  sets `color-scheme: light dark` on code blocks itself, so highlighted code
  follows the reader's scheme under any theme. With class CSS, the generated
  stylesheet does the same through `prefers-color-scheme`.
- **Class-mode highlighted lines** now use the `syntax-hl` class instead of an
  inline style. Regenerate `acdc-highlight.css` with the HTML.
- **Discrete headings are reference targets.** They register generated IDs,
  which follow `idprefix` and `idseparator` and get suffixes on duplicates. They
  resolve by title (`<<A Discrete Heading>>`), and `=== Title [[id,text]]`
  sets both the ID and the link text. October's build warned "invalid reference" for both forms; now both
  resolve. The site index should record discrete heading IDs and titles too, or
  cross-page xrefs to them will disagree with in-page ones.
- **`== Title [[id]]`** sets the heading's ID, as in Asciidoctor.
- **`sectids` unset** gives headings no ID, as in Asciidoctor. References to
  them stay unresolved.
- **Index-pass API:** `SectionRef::effective_id()`,
  `DiscreteHeadingRef::effective_id()`, `SectionRef` equality and hashing by
  node identity (including separate inclusions of the same section), and
  `TocEntryRef::records_heading`.
- **Write errors:** `Converter` output that can't be fully written now fails,
  instead of silently truncating.
- Console and terminal source blocks highlight only the commands, not the
  prompts or the program output.
- Roles split only on ASCII whitespace, as in Asciidoctor.

## 9. Third recheck: `main` at `b43e560b2` (2026-12-05)

- One new commit on `main`: #544, which drops an unused import from HTML-only
  CLI builds. It affects nothing here.
- PR #504 was rebased onto `cab87f88f` (now `e8e6a94f0`). The range-diff shows
  only conflict resolution with the heading-ID changes. The extension sources
  are identical to `ee1462c94`, and all five feedback gaps remain.
- `refs/acdc` is now checked out on `main` at `b43e560b2`. The hooks prototype
  and syntect patch are committed on `asguard-render-hooks-spike` as
  `d8e2dbdaa`. Since `spike/` uses path dependencies on `refs/acdc`, it no
  longer builds: it imports `Processor` and the prototype's `RenderHooks`.
- The scratch port (`Converter` renames, `header()` accessor, `hooks` and
  `hook-overhead` commands removed) builds against `refs/acdc` at `b43e560b2`
  unchanged, and readiness on the real site gives the same findings.
- **`spike/` is now the port.** `src/site_hooks.rs` is deleted, and
  `main.rs` and `Cargo.lock` are replaced. `readiness`, `sandbox`,
  `make-corpus` and `scale` work against `refs/acdc` on `main`. The `sandbox`
  fixture gives the same records as in section 4. To rerun the hooks
  prototype, check out `asguard-render-hooks-spike` in `refs/acdc` and restore
  the old `spike/` code (not kept anywhere else, since `spike/` was untracked).

## 10. Fourth recheck: `main` at `12812abef` (2026-12-09)

#504 was split and merged: #551 (read-only document views), #565 and #566
(parser extensions), #553 (converter and CLI hooks), and #554 (reference
normalizers, restored after the #504 comment). The lists (#522) and terminal
(#523) extensions are merged too. The diagram extension (#521) is still open.
The #504 comment was posted on 2026-12-05 and answered on 2026-12-06; see
`upstream-issues/02-pr504-extensions-feedback.md` for the status of each ask.

### Porting, readiness and scale

- `spike/` builds against `main` with no source changes, despite #551 making
  the owned tree crate-private: the spike only reads through `ast` views. It
  also built unchanged against the #553 branch tip before the merge.
- Readiness on the real site gives the same findings as at `b43e560b2`
  (identical output apart from timings).
- Scale, alternating with the `b43e560b2`-equivalent build, two runs each:

  | Build | Parse | Render | Peak |
  |---|---|---|---|
  | Before (#553 branch tip) | 1.87 s, 1.87 s | 1.48 s, 1.42 s | 1.74 GiB |
  | `main` at `12812abef` | 1.94 s, 2.01 s | 1.33 s, 1.37 s | 1.74 GiB |

  Parsing is within noise. Rendering is slightly faster, consistent with #547
  (highlight themes resolved once per document).

### #504 gaps

| Gap | Status |
|---|---|
| 1. Renderers for every block kind | **Closed.** `BlockRenderer::with_contexts` takes any `BlockContext` (sections, admonitions, sidebars, tables, images and so on); undeclared blocks never reach `accepts`. `HtmlRenderHost::render_children` replaces a container's markup and keeps its content. Nested blocks are offered again |
| 2. Conversion-time xref resolution | **Promised.** Normalizers are back with a `ReferenceContext` (target and location), but can't read the catalog or supply link text |
| 3. Links in generated content | **Accepted for later.** No link variant in `InlineSpec` or `InlineMacroOutput`. The "list items" part of the ask was wrong: `BlockBuilder::unordered_list` already took `InlineSpec` |
| 4. Unknown macro names | **Closed for block macros.** `OptionsBuilder::with_unknown_block_macro_warnings`, CLI `--warn-unknown-block-macros`. `pagelsit::posts[]` gives a located warning; registered names are skipped. The real site gives none. Inline macros aren't checked |
| 5. Default output as a string | **Half done.** Converters capture through `CaptureOutput` instead of forking visitors, but the render host has no capture method |

### New on `main` that Asguard can use

- **Subtree rendering**: `Converter::convert_subtree_to_writer` and
  `convert_subtree_to_string` render a section or a block range as embedded
  HTML. Section and caption numbers, earlier attribute entries and footnote
  numbers stay as in the whole document, and the part defines only the
  footnotes it links to. This unblocks book chunking; xrefs into other chunks
  still point at `#id`, so they need the resolver or post-processing.
- **Reference normalizers** (`RegistryBuilder::register_reference_normalizer`)
  see each reference's source location, including inside includes.
- **`relfileprefix` and `relfilesuffix`** apply in every backend and use the
  parsed xref syntax. With both set to `/`,
  `xref:guide/install.adoc#prereqs[]` gives `/guide/install/#prereqs`. Empty
  link text still shows the URL (`/guide/install/`).
- **Shareable registrations**: catalogs, selections, block renderers and
  docinfo hooks are `Send + Sync`. The HTML `Converter` still holds `Rc`
  counters, so it stays one per thread.
- `Registry::parse` takes the same `Options`, so the site include provider
  works with extensions active. An empty registry still records title sources.
- Docinfo hooks still apply to full documents only.

### Upstream drafts

Drafts 04, 05, 06 and 08 still reproduce (no relevant changes; `{product-nmae}`
stays silent with `attribute-missing: warn`, `{docdir}` expands to a local path,
the include warning still drops the provider message, `data-uri` still embeds
`../outside.txt` as `data:image/txt`). Draft 07 wasn't retested: the CLI was
built without `highlighting`.

## 11. Fifth recheck: `main` at `c09d018db` (2026-12-13)

56 commits since section 10: mostly parser API cleanup for `acdc-parser`
0.12.0 (release PR #604, still open), plus safety fixes and timing reports.
#504 closed on 2026-12-09 as superseded. None of its open asks has landed.

### Porting, readiness and scale

- The spike needed one change: `Options` no longer has a lifetime parameter.
  `Cargo.lock` is refreshed for acdc's new dependencies.
- Readiness gives the same findings as at `12812abef`. The `sandbox` fixture
  gives the same records as in section 4.
- Scale, alternating the two builds, three runs each, is unchanged within
  noise:

  | Build | Parse | Render | Peak |
  |---|---|---|---|
  | `12812abef` | 1.79, 1.73, 1.67 s | 1.40, 1.39, 1.43 s | about 1,740 MiB |
  | `c09d018db` | 1.64, 1.72, 1.71 s | 1.30, 1.52, 1.43 s | about 1,740 MiB |

- Extensions have a cost. Parse only, with unknown-macro warnings on in the
  two extension rows, three runs each:

  | Registry | Parse | Peak |
  |---|---|---|
  | None | 2.07, 1.86, 1.90 s | 1,670 MiB |
  | One normalizer | 2.02, 2.28, 2.68 s | 2,089 MiB |
  | A normalizer and a block macro | 2.23, 2.16, 2.29 s | 2,119 MiB |

  The extra memory is consistent. The timings are noisy. The temporary switch
  used for this isn't kept in the spike. With the normalizer and macro
  registered, readiness findings on the real site don't change.

### Extension API check

`src/bin/extensions.rs` (run `cargo run --release --bin extensions
fixtures/extensions`) uses the merged API the way the plan does:

- The site include provider works alongside extensions, through
  `with_extension_registry`.
- The normalizer sees each authored xref with its own file, inside includes
  too.
- A deferred block macro produces links with `replace_placeholder` and then
  `replace_source`. This works only in paragraphs, and xrefs added this way
  skip the normalizer.
- A theme wrapper split around `Next::render` applies to admonitions,
  including one nested in a list item.
- Each section renders separately with document-wide footnote numbers and the
  same wrappers. Links to the other section stay `#id`.
- `ParseResult` is `Send + Sync`, checked at compile time.

### New on `main` that Asguard can use

- `CompatibilityMode::attribute_references(text)` finds unescaped attribute
  references with byte ranges, for the undefined-attribute lint.
- Block nesting is limited to 12 (a parse error) and inline nesting to 8 (a
  warning), both configurable. The real site hits neither.
- Timings per parse stage and per extension.
- Inline macros can return sequences, through the shared `InlineSpec`.

### Upstream drafts

All five still hold. I reran the examples in 04, 05, 07 and 08, and the
`sandbox` fixture still shows 06. The drafts now cite `c09d018db`. Draft 07's
table uses a rebuilt test document, so its span counts changed from 20 to 16.
None is filed.

### To watch

- #604 and #605: parser 0.12.0 and its migration guide.
- #617: reports much lower parser memory (1.47 GB to 136 MB retained for one
  50 MB document). Re-measure scale when it merges.

## 12. Sixth recheck: `main` at `b83eab077` (2026-12-18)

110 commits since `c09d018db`. About 75 are PDF and LSP work (Typst layout reuse, preview caching), which Asguard doesn't use. The rest are #617 (merged 2026-12-18): compact storage for parsed documents, plus faster parsing, plain-text extraction and HTML rendering. The changelogs list only performance changes: "the read API and converters work as before".

### Porting and readiness

- `spike/` builds with **no changes**.
- `readiness content` is identical: 0 errors, 6 pages with recovered content, 18 section-level warnings, 5 unresolved references, 111 pages without a title, 6 include problems, and 173 undefined attribute references.
- `extensions fixtures/extensions` is identical: normalizer calls (inside the include too), `replace_source` links, admonition wrappers and section rendering.

### Scale

`scale corpus`, 14,140 pages (55.0 MiB), 8 threads, two runs each. `ASGUARD_SPIKE_EXTENSIONS=1` is new: it registers one no-op reference normalizer.

| Variant | Parse | Peak after parse | Render | Peak after render |
|---|---|---|---|---|
| No extensions | 1.6–2.6 s | 541 MiB | 1.6 s | 627 MiB |
| Extension registry (one no-op normalizer) | 2.1–2.8 s | 993 MiB | 2.4–4.0 s | 1,070 MiB |
| Before #617 (`c09d018db`), no extensions | about 2 s | | about 1.5 s | about 1,740 MiB |
| Before #617, one normalizer | | | | about 2,090 MiB |

Without extensions, memory is down 2.8×. With extensions, it's down 2×, but the penalty grows to 1.7×. That's because `parse_file` builds the new compact `storage::Direct` only when `options.extensions.is_none()`: "an extension session can still edit the document". Parses with a registry are converted from the old tree at the end (`storage::Tree::from`), which is smaller than before but larger than direct storage. Rendering with a registry also looked slower, but the two runs differ by 1.6 s, so this needs a quieter measurement before it's a finding.

### Gaps

None of the plan's open gaps changed. There is no xref resolver, no host capture, no inline renderers, no `InlineSpec` links and no asset or index-anchor resolvers. #621–#623 and #627–#629 are still open (relabelled 2026-12-17/18).

### To watch

- Direct storage for parses with an extension registry, perhaps once the session has finished editing. Asguard always parses with a registry, so this is now its main memory cost. It's worth asking upstream whether this is planned before drafting an issue.

## 13. Spike S1: `blueprint` in MiniJinja (2026-12-18)

Question (`issues/spikes/S1-blueprint-in-minijinja.md`): can the site's Pelican theme run in MiniJinja, and what does the port involve? Code: `spike/s1-minijinja/` (MiniJinja and `minijinja-contrib` 3.1.0). Run it with `CARGO_TARGET_DIR=../target cargo run --release -- ../../refs/blueprint/templates --port`.

The harness:
- loads the 27 templates in `refs/blueprint/templates` (the 28th file is `unbundled-stylesheets.txt`);
- uses Pelican's documented Jinja settings (`trim_blocks`, `lstrip_blocks`) but with MiniJinja's HTML autoescaping, which the plan intends;
- enables `minijinja-contrib` (`striptags`) and `pycompat` (Python string methods such as `.split` and `.endswith`);
- ports the 8 custom filters from `plugins/extra_jinja_filters` (in the site repository) to Rust;
- renders the 12 page-level templates with a stub context shaped like Pelican's.

### Result: yes, with two template edits

| Run | Compile | Render |
|---|---|---|
| Templates as they are | 26 of 27; `base.html.j2:77` fails with `unknown statement assets` | All 12 fail, because they extend `base.html.j2` |
| `{% assets %}` stripped, plus one rewrite (`--port`) | 27 of 27 | All 12 render |

The port, in full:

1. **Replace webassets' `{% assets %}…{% endassets %}`** (`base.html.j2:77–97`) with plain `<link>` tags to the copied CSS files. There's no bundling in v1.
2. **Replace `self._TemplateReference__context.name`** (`base.html.j2:119`, the `<body class>`). It's a private Jinja2 attribute holding the template name, which MiniJinja doesn't have. Asguard passes the layout name as a variable (`template_name` in the spike).

Everything else works as written: `extends`, blocks, `include` (including the dynamic `{% include article | index_template(...) %}`), `groupby('date.year')`, `sort(reverse=True)` and `sort(attribute=...)`, the `d` alias, `striptags`, `count`, `first`, `join`, and loop variables.

### What the template data must provide

This is the contract for #25. Pelican passes Python objects, and the theme relies on how they behave:

- **Dates are objects**, with `year`, `month` and `day` attributes (for `groupby`), an `isoformat()` method (9 calls), and an ISO rendering by default.
- **The paginator page has methods**: `has_previous()`, `has_next()`, `previous_page_number()` and `next_page_number()`, plus `number` and `object_list`.
- **Tags and Categories** print as their name and have `url` and `slug`. They need `custom_cmp`: without it, `article.tags|sort` silently leaves them unsorted (`Sigur Rós` stayed before `music`). Equality (`cat == category`) works without it.
- **Context variables Pelican provides implicitly**: `output_file` (`header.html.j2:32`, `link.endswith(output_file)`, which is an error when missing) and the template name.
- **Pelican-named settings**: `SITENAME`, `SITEURL`, `ICONS`, `SITE_LINKS`, `LINKS`, `SOCIAL`, `HEADER_LINKS`, `INDEX_TEMPLATE_FOR_TAG`, `COLOPHON_*`, `DISPLAY_CATEGORIES_ON_MENU` and so on. The port can rename them to Asguard's `site` and `page` structure, or a compatibility layer can provide them. That decision belongs to #10 and #25.

### Autoescaping

Pelican doesn't autoescape, so the theme prints setting values raw. With MiniJinja's autoescaping:

- **Page HTML** (`content`, `summary`, `toc`) must be passed as safe strings. Done that way, nothing is double-escaped.
- **HTML-valued settings must be marked safe too.** The icon SVGs in the link lists came out as `&lt;svg&gt;` until the stub marked them safe; marking them safe brought every page to zero double-escaped fragments. That affects `ICONS`, the menu `icon` values (#24) and `COLOPHON_CONTENT`.
- MiniJinja escapes `/` as `&#x2f;` inside attribute values (`href="https:&#x2f;&#x2f;…"`). It's valid HTML, but it changes the output byte-for-byte. That doesn't matter for the cutover gate, which compares URLs rather than HTML.
- Filters that return HTML must return safe strings. The ported `archive_date_format`, `sidebar_date_format`, `rating` and `typogrify_amp` all do; `typogrify_amp` escapes its input first.

### Custom filters

All 8 are short and were ported in about 120 lines:

| Filter | What it does |
|---|---|
| `archive_date_format` | `28<span class="day_suffix">th</span> May, 2023` |
| `sidebar_date_format` | The same with the weekday (`Wed 21st September, 2022`); weekdays checked |
| `month_name` | `5` becomes `May` |
| `rating` | Star icons followed by `&#8239;4/5` |
| `tagsort_name` | Sorts (Tag, Pages) pairs by name |
| `tagsort_count` | Sorts (Tag, Pages) pairs by count, descending |
| `typogrify_amp` | Wraps `&` in `<span class="amp">` |
| `index_template` | Picks `index_item_<name>.html.j2` from `INDEX_TEMPLATE_FOR_TAG` |

These are theme filters, not Asguard features. They need a home: either a small set of built-in filters in Asguard (date formatting with an ordinal suffix is common), or a theme extension mechanism, which the plan defers to the plugin phase. For v1, the simplest option is built-in filters with generic names and theme-supplied formats.

`index_template` duplicates the plan's "most specific layout wins" lookup. #22 could replace it with a lookup by Tag (`index_item-til.html`), though the dynamic include works as it is.

### Existing theme bugs found (Pelican has them too)

- `period_archives.html.j2:9` prints `{{ date_month }}`, the list of articles, as the month heading. `archives.html.j2` uses `month|month_name`.
- `period_archives.html.j2:8` groups `dates`, not `date_year`, so every year lists every month.

### Not covered

- Pelican's real output, compared side by side. Visual checks are part of the cutover gate (#31).
- `analytics`, `disqus` and `twitter` templates beyond compiling: their settings are off on the live site.
- Whitespace: compared with Pelican, trimming differs only where the templates use `-` modifiers, which they mostly don't. That isn't checked here and doesn't matter for the gate.

## 14. Spike S2: titles and summaries for Listings (2026-12-19)

Question (`issues/spikes/S2-standalone-inline-html.md`): Listings, menus and Feeds show Page titles. Can a title's inlines be rendered as HTML on their own? And how should Listing summaries be chosen? Code: `spike/src/bin/titles.rs` and `spike/src/bin/summaries.rs`, against acdc `b83eab077`:

```sh
cd spike
cargo run --release --bin titles -- ../refs/content
cargo run --release --bin summaries -- ../refs/content ~/Projects/duncanlock.net/published_output
```

### Titles: there's no inline entry point, and v1 doesn't need one

acdc has no public way to render inlines on their own. Subtree rendering takes sections and runs of top-level blocks. `HtmlRenderHost::title` renders a block's title, but only inside a block renderer, and the document title isn't a block. The rendering functions in `inlines.rs` are `pub(crate)`.

The spike tried three ways:

| Way | How | Result |
|---|---|---|
| `full` | Convert the page without `embedded`, then cut the `<h1>` out of `<div id="header">` | Correct HTML. It renders the whole page a second time, which on this site costs as much as the body render. It depends on the frame's markup. |
| `mini` | Parse a document of just the title line and the header's attribute entries, then do the same | The same output as `full` on all 139 titles, at about a tenth of its cost (6 ms for the site). It still depends on the frame's markup. |
| `text` | `InlineTextTransform::default().rendered().decode_char_refs(true)` on the title, and let the template escape it | Plain text with the typographic replacements applied (`—`, `…`, `’`, `©`). |

**On `refs/content`, `text` is the same as acdc's heading HTML for all 139 titled pages**, once the character references are decoded. The only difference is the zero-width space acdc puts after an ellipsis. No title uses inline formatting. 28 titles use characters that need escaping or replacing: `&` 19 times, plus `--`, `...` and apostrophes. `text` handles all of them.

The titles with markup that the spike made up show what title HTML would cost in a Listing:

- `code`, emphasis, `#mark#`, `^sup^` and `~sub~`: `text` loses the formatting and keeps the words.
- **Links and xrefs**: `full` puts an `<a>` inside the Listing's own `<a>`, which is invalid HTML. Title HTML for a Listing needs links rendered as their text, as the TOC does with `toc_mode`. acdc doesn't offer that outside the TOC.
- **Footnotes**: `full` renders a link to `#_footnotedef_1`, which doesn't exist on a Listing page. `text` gives `[1]`.
- **Anchors** (`[[id]]`): `full` repeats the id on every page that shows the title.
- `pass:[<b>…</b>]` passes through in both ways, as raw HTML. In `text` the template escapes it, so it shows as literal tags, which is arguably right for a `<title>` element.

Two traps for #12 and #25:

- **acdc splits titles at the last `: `**, as Asciidoctor does. 23 pages have a subtitle (`Review: Florence + the Machine Gig…`). `header.title()` on its own gives `Review`. A Page's title is the title, then `: `, then the subtitle. The `<h1>` does this already.
- **Attribute references in the title aren't resolved** if the attribute is set below the title line in the header. `= Attribute {product} in a title` followed by `:product: Asguard` keeps `{product}`. I believe Asciidoctor resolves it, but couldn't check because the local Asciidoctor doesn't run. No title on this site uses an attribute, so it doesn't affect v1.

**Decision for v1:** a Page's title is plain text from `InlineTextTransform`, as above, with the subtitle joined on. Templates escape it. Title HTML waits until a Page needs it; if one does before acdc has an entry point, use `mini`. The ask is [U3](../issues/upstream/U3-ask-inline-html.md).

### Summaries: the plan's rule, with a word budget and two fixes

What Pelican does: `SUMMARY_MAX_LENGTH = 140`. Pelican cuts the content HTML after 140 words, whatever comes next, including section headings and images. TILs use the theme's `index_item_minimal`, which shows `:summary:` and never the summary itself.

What the plan says: `:description:`, then an `[abstract]` block, then the preamble cut at a block boundary.

On the 66 published posts:

- No post has `:description:`, and no post has an `[abstract]` block. `:summary:` (6 posts, which migrate to `:description:`) is on drafts and TILs only. In v1, the preamble is the summary.
- 8 posts open with a `[.lead]` paragraph: one written as a summary.
- **The rule used:** take whole top-level blocks of the preamble while the total stays within 140 words; always take the first one. 36 preambles fit whole, 28 are cut and 2 posts have no preamble.
- **Length:** Pelican's summaries are 130–150 words. With the rule, the median is about 110 words, and none go over 140. Some are much shorter, because their preamble is short: `sci-fi-short-stories…` has 25 words, its `[.lead]`, where Pelican ran on into the first section and its image. That's arguably better. It's the author's own summary, without a stray heading.

Two cases need a rule the plan doesn't have:

1. **No preamble** (2 posts: `better-figures-images-plugin-for-pelican`, `how-i-compress-png-files-on-this-website`). Both start with a section. Fall back to the first section's blocks, without its heading, with the same budget. Pelican shows that heading and text.
2. **A preamble whose first block is a figure** (`magic-phone-numbers…`). The rule takes only the figure, because the next paragraph is too long, so the summary is a picture and its caption. The fix is to always take blocks up to and including the first paragraph, even if that goes over the budget.

Summary HTML from `convert_subtree_to_string` also needs a cleaning pass before it goes on a Listing page. Three posts' summaries have one of these problems:

- **Footnote definitions:** a subtree ends with the definitions of the footnotes it references. On a Listing page each summary adds its own `<div id="footnotes">`, and their ids repeat.
- **`#` links:** footnote references and in-page xrefs point at `#id`, which isn't on the Listing page. Pelican's summary for `a-marvellous-incomplete-compendium…` has the same 6 broken links today.
- **Element ids** from the summary repeat on every Listing page that shows it.

The fix is a small HTML rewrite of each summary, using an HTML rewriter such as `lol_html` rather than regular expressions:

- remove the footnotes `<div>`;
- point `href="#…"` at the Page's URL, so footnote references go to the footnote on the Page, whose numbers are document-wide;
- remove `id` attributes.

The conversion-time xref resolver ([U1](../issues/upstream/U1-offer-xref-resolver.md)) would make the second step unnecessary.

Summaries also contain links (34), code listings (26) and images (24). Pelican's summaries contain the same, and the theme handles them.

**Decision:** the summary is the first of these that exists:

1. `:description:`;
2. an `[abstract]` block;
3. the preamble's top-level blocks, as many as fit in 140 words, but always up to and including the first paragraph;
4. if there's no preamble, the first section's blocks, chosen the same way.

The word budget is a site setting (`summary-words`, default 140, like Pelican). The cleaning pass runs on the result. The plain-text form, for `<meta name="description">`, is `InlineTextTransform` over the same blocks.

## 15. Seventh recheck: `main` at `7a478781c` (2026-12-20)

42 commits since `b83eab077`. The spike builds with no changes and no warnings. Readiness on `refs/content` is the same: 0 errors, 6 recovered pages, 18 `SectionLevelOutOfSequence`, 5 `UnresolvedReference`. The 6 include failures now have their own warning kind, `IncludeSource`. The new checks are in `spike/src/bin/recheck7.rs`:

```sh
cd spike && cargo run --release --bin recheck7 -- ../refs/content
```

### Upstream issues closed

Five of the six issues filed from drafts 04–09 are closed. Only #628 (image reads for `data-uri` and inline SVG) is still open.

| Issue | Draft | Fixed by | Checked on the site |
|---|---|---|---|
| #621 `attribute-missing=warn` in body text | 04 | #637 | With `attribute-missing=warn`, acdc reports 148 `MissingAttribute` warnings, each with a location: `{static}` 145, `{fn-subl}` 1, and two new ones, `{num_threads}` (a code span in `includes/posts/thanks-david-peter-sharkdp/hyperfine.adoc`) and `{content-goes-here}` (`using-asciidoc-for-blogging.adoc`). The 20 `{filename}` references sit inside `++` passthroughs, so they're correctly not attribute references. I didn't trace why `{static}` gives 145 warnings where the output has 152 occurrences. |
| #622 caller `user-home`, concealed paths | 05 | #636, #640 | `with_conceal_paths(true)` gives `docdir` empty, `docfile=403.adoc` and `user-home=.`. Include resolution is unchanged. |
| #623 provider error in include warnings | 06 | #644 | `WarningKind::IncludeSource { target, error }` carries the provider's error. |
| #627 `source-highlighter` values | 07 | #632 | `none` and unset turn highlighting off. `giallo` and an empty value turn it on without a warning. **Any other name (`rouge`, `syntect`) turns it on and warns once per document.** |
| #629 `docinfodir` confinement | 09 | #635 | Not checked; Asguard reads docinfo itself. |

### The conversion-time xref resolver landed (#649)

This is the resolver the maintainer promised on #504. `acdc_converters_core::Options::builder().reference_resolver(|xref| …)` takes a `Send + Sync + 'static` closure. The closure returns a `ReferenceResolution { url, text }`, or `None` for acdc's default output. How it behaves:

- It's called for interdocument xrefs, and for local targets the document doesn't define. Targets the document defines never reach it.
- Author-written link text always wins. `text` only fills empty link text, and `url` can be supplied on its own.
- `xref.location().start().include_chain()` names the included files the xref came through, so a link inside a Partial can be resolved against the Partial's own folder.
- It's set on the converter's options, once per `Converter`, and it isn't told which page is being converted. Asguard can either keep the current page in a thread-local, set before each conversion, or build a `Converter` per page. Building one takes 3.4 µs, because the highlighter loads lazily.

**On the site:** the migration turns `link:++{filename}x.adoc++[text]` into `xref:x.adoc[text]`. A resolver with a thread-local current page, and a stand-in Site Model mapping source paths to Pelican URLs, resolved all 24 cross-page links to their dated URLs (`/blog/2013/05/29/better-figures-images-plugin-for-pelican/`). That includes the one inside `includes/posts/thanks-zachary-yedidia-zyedidia/micro.adoc`, which is resolved through the include chain. It needed no reference normalizer, no `relfileprefix` and no `relfilesuffix`.

**What it means for Asguard:**

- **v1 needs no extension registry at all.** The reference normalizer (#14) was v1's only extension. With the resolver mapping URLs at conversion time, parses use acdc's compact storage. At 14,140 pages, that's 543 MiB after parsing instead of 988 MiB, and 631 MiB after rendering instead of 1,064 MiB. The resolver also maps to any URL scheme directly, so Pelican's dated URLs need no target rewriting.
- **Empty link text works across pages**, with the text taken from the Site Model (the title or reftext), as plan §4 wanted.
- **`<<knuth84>>` on a page without that anchor** reaches the resolver too, so the docs-site case in plan §4 no longer waits on upstream.
- **Book chunking:** in-book anchors whose chunk doesn't contain them can be sent to the right chapter page, but only if the chunk doesn't contain them. Subtree rendering keeps the whole document's catalog, so the resolver isn't consulted for in-document targets. That case still needs post-processing.
- U1 (offer to write the resolver) is done upstream.

### Other changes

- **Speed:** parsing and preparing documents with extensions uses less time (#654, #655, `60a0babf7`). Memory with extensions is unchanged: compact storage is still used only without a registry (`acdc-parser/src/lib.rs:551`). Scale on 14,140 pages, two runs each:

  | | Parse | Peak after parse | Render | Peak after render |
  |---|---|---|---|---|
  | No extensions | 1.41–1.46 s | 543 MiB | 1.44–1.56 s | 631–636 MiB |
  | One no-op normalizer | 1.61–1.81 s | 988 MiB | 1.61–1.66 s | 1,064–1,069 MiB |

  Rendering with a registry took 1.6 s, against 2.4–4.0 s on 2026-12-18. The slowdown S5 was asking about has mostly gone.
- **Parser fixes that match Asciidoctor:**
  - `<<Block Title>>` finds titled blocks with ids (#645).
  - `= Guide [[top]]` sets the document id (#646).
  - Invalid anchors such as `[[1abc]]` stay literal and warn (#648).
  - Closing heading markers (`== Title ==`) warn (#647).
  - `data:` image URIs are accepted (#651).
  - Doubled formatting markers nest correctly (#620).
  - Single-line `ifdef` accepts brackets (#619).
  - Unclosed brackets no longer take cubic time (#631).
  - `ifeval` follows Asciidoctor 2.0.26 (#659–#665).
  
  None of them changes anything on `refs/content`: no closing markers, no `ifeval`, and the same warnings as before.
- **#638** restructured document storage internally. The public API Asguard uses is unchanged.
- Still not there: capture of default output on the render host, inline renderers, links in `InlineSpec`, asset and index-anchor resolvers, an entry point for rendering inlines on their own (U3), and #628.

## 16. Spike S3: Pelican-compatible slugs (2026-12-20)

Question (`issues/spikes/S3-pelican-slugs.md`): do Tag and Category slugs computed in Rust match Pelican's, so their URLs don't change? Code: `spike/src/bin/slugs.rs`, the Rust slug function, which reads values on stdin and prints slugs. The Python side was a scratch script that used Pelican's own code. To rerun it, build a Python 3.12 environment with `pelican==4.11.0` and `unidecode==1.4.0`, the versions in the site's `uv.lock`. The site's own `.venv` is currently empty, after a `uv sync` under Python 3.14 failed.

### Pelican's rules, from its source

- **The steps:** `pelican.utils.slugify` runs MarkupSafe `striptags`, which also unescapes entities. Then it applies NFKC, `unidecode`, four regex substitutions (drop `[^\w\s-]`, trim, collapse `[-\s]+` into `-`), lower case and `strip()`.
- **Settings:** Tags and Categories use `SLUG_REGEX_SUBSTITUTIONS` unless `TAG_` or `CATEGORY_REGEX_SUBSTITUTIONS` is set. The site sets none of them, nor any `SLUGIFY_*` setting.
- **Identity:** a Tag or Category is hashed and compared by its slug.
- **Metadata:** the site's `asciidoc_reader` reads `:key:` lines anywhere in the file, not just in the header. Pelican splits Tags on `;` if there is one, otherwise on `,`.
- **Categories from folders:** `USE_FOLDER_AS_CATEGORY` takes the file's immediate folder. Every post in a nested folder (`posts/tech/til/`, `posts/tech/thanks/`, `posts/home & garden/til/`) sets `:category:` explicitly, so the folder under `posts/` gives the same answer. The 6 Drafts directly in `posts/` would get the Category `posts` from Pelican.
- **Page slugs:** all 139 Pages and posts have an explicit `:slug:`, so v1 never computes one from a title.

### Result: identical on the site

The scratch script ran the site's real reader over `refs/content` and gave 418 Tag and 132 Category assignments. That's 166 Tags and 7 Categories, Drafts included. Four Category names are also Tags, so there are 169 distinct strings.

- The Rust function (`striptags` with full HTML entity decoding, NFKC, `deunicode_with_tofu(value, "")`, the same substitutions, lower case and trim) gives **Pelican's slug for all 169 strings**, so for every Tag and Category. That includes `Sigur Rós` → `sigur-ros`, `Paweł Kuna` → `pawel-kuna`, `Florence + the Machine` → `florence-the-machine`, `Nick Cave & Warren Ellis` → `nick-cave-warren-ellis` and `home & garden` → `home-garden`.
- **Compared with what's live:** all 165 Tag pages and all 4 Category pages in `published_output` are in the computed set. The other files there are pagination pages (`howto2.html`, `tech2.html`…). The computed extras are Drafts, plus `firefox`, whose TIL post seems to postdate that copy of the output.
- No Tag has two spellings with the same slug, so the "most common spelling" rule isn't exercised yet.

### Stress test: where the transliterators differ

58,903 single characters (every assigned code point in the BMP, plus the symbol and emoji planes, each written as `a<c>b`), plus 69 realistic words in many scripts. Each Rust option is compared with Pelican:

| Transliterator | Differences | Pelican drops it, the crate maps it | Genuine disagreements | Realistic words wrong | Site values wrong |
|---|---|---|---|---|---|
| `deunicode` 1.6.2 | 13,330 | 13,140 | 190 | 2 (emoji) | 0 |
| `unidecode` crate 0.3.0 | 10,403 | 10,070 | 333 | 0 | 0 |
| `any_ascii` 0.3.3 | 41,073 | 13,208 | 27,865 | 11 | 0 |

- **`deunicode`** maps 13,140 characters that Python's `unidecode` has no entry for and drops. Those are mostly CJK, plus scripts such as Vai, Tai, Ethiopic and Coptic. The genuine disagreements are:
  - Japanese kana: `し`, `ち` and `つ` give `si`, `ti` and `tu` where `unidecode` gives `shi`, `chi` and `tsu`;
  - Hebrew (`כ` gives `k`, not `kh`);
  - 5 Chinese characters, and Ukrainian `Є` (`e`, not `ie`);
  - newer currency signs, chess and card symbols, and Braille;
  - **emoji**: `unidecode` drops them, while `deunicode` names them (`😀 emoji` gives `grinning-emoji`, not `emoji`).

  Every Western European name in the test matches: `Björk`, `Dvořák`, `Łódź`, `Straße`, `Ærøskøbing`, `Søren`, `Đorđe`, `Lech Wałęsa`, `Nguyễn` and others.
- **The `unidecode` crate** is a port of older tables. It agrees on all 69 words, emoji included, but drops about 70 Latin letters that both Python and `deunicode` map (`ᴀ`, `ᵬ`, `Ɐ`…). It's also unmaintained.
- **`any_ascii`** has different romanisation rules and is far off.

**Off-the-shelf slug crates** (`SLUG_CRATE=slug` or `SLUG_CRATE=slugify-rs`): both are built on `deunicode`, and both get all 169 site strings right. They differ from Pelican on 10 of the 69 words, because they turn every non-alphanumeric character into a separator, where Pelican deletes punctuation and keeps `_`:

| Value | Pelican | `slug` 0.1.6 / `slugify-rs` 0.0.3 |
|---|---|---|
| `Node.js` | `nodejs` | `node-js` |
| `rock'n'roll`, `it’s` | `rocknroll`, `its` | `rock-n-roll`, `it-s` |
| `AT&T`, `Q&A` | `att`, `qa` | `at-t`, `q-a` |
| `½ price` | `12-price` | `1-2-price` |
| `snake_case tag` | `snake_case-tag` | `snake-case-tag` |

Neither crate lets you change that rule. The two crates gave the same output on all 274 phrases in `spike/pelican-slugify/phrases.txt`, and `spike/pelican-slugify/` has a copy of Pelican's code and a harness for comparing them.

`deunicode` must be called as `deunicode_with_tofu(value, "")`. Plain `deunicode()` puts `[?]` where `unidecode` puts nothing.

### Decision for #21: the `slug` crate, with no override table

Decided by Duncan on 2026-12-20, after comparing the outputs in `spike/pelican-slugify/`.

- **Asguard uses `slug::slugify` rather than its own Pelican-rules function.** It gives Pelican's slug for all 169 site strings, so no existing Tag or Category URL changes. Where it differs from Pelican, on punctuation, `_` and emoji, its output is the less surprising one, and Asguard shouldn't copy Pelican's quirks for values that have no URL yet.
- **Why `slug` and not `slugify-rs`:** the output is the same. `slug` is a single 75-line function whose only dependency is `deunicode`. It's also far more widely used: 51.0M downloads against 0.3M. `slugify-rs` adds macro options (stop words, separator, maximum length, random suffixes) that Asguard doesn't need.
- **Input must be plain text.** `slug` doesn't strip tags or decode entities, so `Ben &amp; Jerry` would give `ben-amp-jerry`. Asguard decodes character references in the value first.
- **Guarding against drift:** a later `slug` or `deunicode` release could change a slug that an existing value uses. A unit test pins the site's 169 strings to their current slugs, and `asguard check --previous` (#29) catches any URL that disappears. `Cargo.lock` pins the versions in between.
- An override table (`site.toml`: value → slug) isn't needed now. It's the escape hatch if a future value must keep a slug that `slug` doesn't produce.

## 17. Eighth recheck: `main` at `7ecac0fee` (2026-12-22)

14 commits since `7a478781c`, from 2026-12-20 and 2026-12-21. None change an API that Asguard uses, and none of them affect the site.

**What landed:**
- **Markdown import** (`acdc-import-markdown`, `acdc import`): new crate with `import(markdown, Variant::Gfm | Variant::CommonMark)`, which returns AsciiDoc source and warnings. The site has no Markdown content, so v1 doesn't need it. It could support a later `asguard import`, or migration for other people's Markdown sites.
- **`--failure-level` in the acdc CLI** (#672): `info`, `warn` (alias `warning`), `error` and `fatal`. Output is still written, as in Asguard's plan (#6). Asguard plans `error`, `warn` and `none`; accepting `warning` as an alias would match acdc.
- **Parser fixes, Asciidoctor mode:**
  - `//` lines after a table in a compound block (#674);
  - comments next to the fence of a quote or verse block (#673);
  - attribute entries inside quote, example, sidebar and open blocks now take effect for later conditionals and includes, as in Asciidoctor (#673);
  - `ParseResult::preprocessed_source()` keeps more comments, and `ParagraphRef::source_text()` gives a paragraph's body. Asguard uses neither.
- **HTML:** `[start=0]` ordered lists start at zero. The site doesn't use it.
- Tests (#669), and README and CI changes.
- **#628** (P8) is still open.

**Checks** (the spike built against both revisions; a `DUMP_HTML=<dir>` option on `readiness` writes each page's HTML):
- **Site output:** all 140 pages give byte-identical HTML at both revisions. The warnings are the same: 0 errors, 6 recovered pages, 6 `IncludeSource`, 18 `SectionLevelOutOfSequence`, 5 `UnresolvedReference`.
- **`recheck7`:** same output, apart from timings.
- **Scale** (14,000 pages, alternating runs): parse 1.45–1.57 s at `7ecac0fee` against 1.42–1.54 s before, which is noise. Peak memory after parsing is 545 MiB against 539–540 MiB. Rendering takes 1.65–1.72 s against 1.68–1.80 s.

**Plan changes:** checked-against revision updated. The diagnostics table no longer says P5 and P6 are pending.

## 18. Spike S4: Word Count from a Document (2026-12-22)

`spike/src/bin/wordcount.rs` walks each post's Document and counts the words a reader reads. It ran over the 119 posts in `refs/content/stats/stats.csv`, which is `wc -w` on the source, minus lines starting `:`, `image::` or `video::`. Use `--text <post>` to print the extracted text.

### What the walk does

- **Structure:** `DocumentRef::descendants()` visits every block, list item, description-list term and definition, table row and cell. Listing, source, literal, passthrough, comment and STEM blocks have no children in the walk, and their bodies are never read, so excluding them takes no extra code.
- **Counted text:**
  - the document title and subtitle;
  - section and discrete-heading titles, and every other block's title (captions, including those of listings and images);
  - paragraph content, which also covers table cells, admonitions and example, sidebar, open and quote bodies;
  - list item principals, description-list terms and definitions;
  - verse content, and quote and verse attribution and citation;
  - footnote definitions, from `DocumentRef::footnotes()` and `TableCellRef::footnotes()`, counted once and not at the marker.
- **Inline text:** a short walker over `ContentRef::inlines()`. It skips footnote and callout markers, anchors, inline images and icons, concealed index terms, inline STEM, and raw passthroughs (`Raw` with no substitutions). It recurses into formatted spans, and gives every other node to `InlineTextTransform::rendered().decode_char_refs(true).references(doc.references())` through `write_inlines(iter::once(node))`. That gives link text (or the URL when there is none), xref text resolved from the catalog, and smart quotes. Plain `content_to_string` isn't enough: it writes footnote markers as `[1]`, images as `[alt]` and passthrough text as is.
- **Not counted:** image alt text (it's shown only when the image is missing), attribute entries, the header's author and revision lines, generated caption prefixes (`Figure 1.`), and admonition labels.
- **Speed:** parsing and walking all 119 posts on one thread takes 69 ms in total.

### Counting words

Three methods, on the same extracted text, for the 65 published posts:

| Method | Published total |
|---|---|
| `stats.csv` (`wc -w` on source) | 49,722 |
| Whitespace tokens | 44,505 |
| **Whitespace tokens with a letter or digit** | **43,435** |
| Unicode word boundaries (UAX #29, `unicode-segmentation`) | 44,729 |

- Plain whitespace tokens count `-`, `—`, `&` and `…` as words.
- UAX #29 splits URLs, paths, hyphenated words and version numbers into many words. A draft whose only content is a long link goes from 2 words to 23. It also gives one word per Han character, which is right for CJK but makes the count incompatible with the Western reading speeds that reading time uses.
- **Rule:** split the extracted text on Unicode whitespace, and count the tokens that contain at least one letter or digit (`char::is_alphanumeric`). It is close to `wc -w`, so it reads like the old figures, and it ignores stray punctuation. The site has no CJK prose; a site that has some would need UAX #29 for those runs.
- Inline monospace is counted, as part of the sentence it's in. It's 476 of the 43,435 published words (1.1%).

### Comparison with `stats.csv`

| Post | `stats.csv` | Word Count | Why it differs |
|---|---|---|---|
| Reddit automatons (the longest) | 3,522 | 3,776 | Each `{fn-…}` is one word in the source but expands to a footnote: 326 footnote words |
| Using Windows after 15 years on Linux | 3,006 | 2,824 | Markup, URLs and 3 code blocks removed |
| Sunshine Coast kayak trip | 2,541 | 2,467 | 298 caption words; `image::` lines dropped either way |
| Smart guide to Stack Overflow | 2,487 | 2,535 | 148 footnote words |
| Better figures and images plugin | 1,937 | 1,412 | 15 code blocks |
| Switching to Compton in XFCE | 2,193 | 853 | 5 code blocks: 61% of the old count was code, config and markup |
| Useful Thunar custom actions (tables) | 884 | 675 | 16 code blocks; table cells are counted |
| Florence + the Machine review | 175 | 398 | The setlist is an include: `wc` counted one line |
| Sigur Rós review | 223 | 363 | Setlist include |
| Thanks, David Peter | 71 | 409 | Includes, and the post has grown since `stats.csv` was made |

- 56 published posts count lower and 9 higher. Lower is code and markup; higher is includes and footnote attributes.
- `stats.csv` is out of date: the five thanks posts have been renamed (`thanks-david-peter` is now `thanks-david-peter-sharkdp`) and have grown. The spike finds a post by its slug, or by a slug that extends it.
- Published total: 49,722 → 43,435 (−12.6%). The stats page's totals and the plots will drop by about that much when they switch to Word Count.

### Decision for #18

Use the walk and the counting rule above. Reading time divides Word Count by the configured rate.

## 19. Spike S5: render cost of an extension registry (2026-12-22)

acdc `7ecac0fee`, the 14,000-page corpus (54.5 MiB of AsciiDoc, the site 100 times), 8 threads unless stated. The machine wasn't idle: load average 2–7 during the runs. `ASGUARD_SPIKE_EXTENSIONS` now takes `empty` (a registry with nothing registered) as well as `1` (a no-op reference normalizer).

**Medians of 5 runs each, interleaved:**

| Registry | Parse | Peak after parsing | Render | Peak after rendering |
|---|---|---|---|---|
| None | 1.34 s | 545 MiB | 1.35 s | 631 MiB |
| Empty | 1.56 s (+16%) | 988 MiB (+81%) | 1.63 s (+21%) | 1,063 MiB |
| No-op normalizer | 1.57 s (+17%) | 988 MiB (+81%) | 1.59 s (+18%) | 1,060 MiB |

An earlier set of 5 runs (none against no-op only) gave medians of 1.29 s against 1.55 s for parsing and 1.34 s against 1.46 s (+9%) for rendering.

**Single-threaded** (`RAYON_NUM_THREADS=1`, 3 runs each, medians): parse 5.94 s against 7.72 s (+30%), render 5.27 s against 6.44 s (+22%), with no registry and the no-op normalizer.

**Findings:**
- **The slowdown is real but modest:** about 10–20% for rendering and 15–30% for parsing, or 0.1–0.3 s at 14,000 pages. The 2.4–4.0 s renders from 2026-12-18 were noise, or were fixed by acdc's performance work since.
- **It's the registry, not the extension.** An empty registry costs the same as one with a normalizer, so the cost comes from the parse not using compact storage (`acdc-parser/src/lib.rs`, `options.extensions.is_none()`), not from calling the extension. Rendering is presumably slower because it reads the larger direct storage; I didn't profile it.
- **Memory is the bigger cost:** +81% after parsing, as in §12 and §15.
- For the site's 140 pages none of this is noticeable. It matters for docs sites at the 10,000-page scale, once site macros need a registry.

**Decision:** mention the render and parse timings in U2, alongside memory, and point out that an empty registry pays the full cost. Ask whether a registry with no parse-time extensions (or none that edit the tree) could keep compact storage. Nothing changes for v1, which uses no registry.

## 20. Ninth recheck: `main` at `bccfd58ff` (2026-12-24)

20 commits since `7ecac0fee`. None change an API that Asguard uses, and none of them affect the site.

**What landed:**
- **Draft-mode preprocessing** (#702): Draft mode now runs `def::name[]` and `undef::name[]` directives before parsing, as in SDR-10, and `:name:` no longer enables `ifdef::name[]`. Asguard uses Asciidoctor mode, which keeps its behaviour. This matters only if Asguard ever offers Draft mode: `ifdef` in a site's content would need `def::` lines.
- **Attribute precedence and names** (#701): both modes now use the same order. A locked caller attribute wins, then a document entry, then a soft caller attribute, then the default. Names supplied by the caller ignore case, and `OptionsBuilder::attribute()` lookups ignore case too. This matches the plan's split (§3): `with_attributes` values stay locked, and a page's own entries still override `with_defaults` values. Body entries now override header entries whatever their capitalization.
- **Parser fixes:** formatted attribute values keep their formatting and hard line breaks (#688, #699); nested passthroughs inside attribute macros (#700) and inline STEM (#698); header fields and include offsets applied in source order (#687); the first section level is checked after comments (#689).
- **Markdown import:** many HTML-in-Markdown cases, which the site doesn't need.
- **Unchanged:** the converters still declare no `rust-version` (draft 11 still applies). acdc still uses giallo 0.6.0 with `dump` (draft 12 still applies). #628 (P8) is still open.

**Checks** (the spike built against both revisions):
- **Site output:** all 140 pages give byte-identical HTML at both revisions. The warnings are the same: 0 errors, 6 recovered pages, 6 `IncludeSource`, 18 `SectionLevelOutOfSequence`, 5 `UnresolvedReference`.
- **Scale** (14,000 pages, three alternating runs): parse 1.14–1.17 s at `bccfd58ff` against 1.13–1.14 s before, render 1.10–1.21 s against 1.10–1.11 s. Peak memory after parsing is 550 MiB at both. The differences are within noise. These runs are faster than §17's at both revisions, so the machine is faster today; compare only within one section.
- **Workspace:** the pin moved to `bccfd58ff`. clippy, tests and the no-highlighting build pass. Rust 1.98 builds and 1.97 fails on `map_or_default`, as before.

## Still to do

- Follow #628 (draft 08), the last open issue from drafts 04–09. #621–#623, #627 and #629 closed on 2026-12-18 and 2026-12-19 (§15). The #504 comment (draft 02) is posted and answered, and its resolver landed as #649.
- Follow #714 (draft 11, converters `rust-version`). Draft 12 (giallo, pure-Rust zstd decoding) is not filed yet.
- Theme compatibility spot checks: skipped for now.
