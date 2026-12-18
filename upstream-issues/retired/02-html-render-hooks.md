# Proposal: render hooks, so applications can customise HTML output without forking the converter

**Type:** feature proposal · **Crates:** `acdc-converters-core`, `acdc-converters-html`

## Summary

Add a small, opt-in hook interface to the HTML converter: a block hook that can
replace or wrap any block's default output, and a link resolver for
cross-references the document can't resolve on its own. With no hooks
installed, output and performance are unchanged.

I've built a working prototype (about 110 changed lines plus a new 140-line
module) and measured it. Details, findings and open questions are below.

## Motivation

I'm building a static site generator on acdc. It renders each page with the HTML
converter in embedded mode, and needs to take part in rendering in a few places:

- **Cross-page links.** `xref:guide/install.adoc#prereqs[]` should point at the
  page's real published URL (folder-style URLs, a base path, pages that moved),
  and empty link text should come from the target page's section title, which
  only the site knows.
- **Site-wide references.** A plain `<<knuth84>>` should resolve to an entry in a
  shared bibliography page when the current page doesn't define that ID.
- **Theme overrides.** A theme should be able to restyle one kind of block (say,
  admonitions) and keep acdc's Asciidoctor-compatible HTML for everything else.
  Asciidoctor supports the same idea with per-node templates (`-T`), falling back
  to the built-in converter.

Today the only options are post-processing the HTML or forking the converter.
The `parser-model-refactor` branch makes the concrete visitors crate-private,
which is reasonable, but it also closes off wrapping `HtmlVisitor` from outside,
so a supported extension point becomes the only clean route.

The parser already has a precedent for this pattern: `IncludeSourceProvider`
lets the caller supply include contents while acdc keeps ownership of
resolution and safety. Render hooks are the output-side equivalent.

## Proposed API

```rust
// acdc-converters-html
pub trait RenderHooks: Send + Sync {
    /// Return `None` to keep the default output. Return `Some(..)` after
    /// writing a replacement through `ctx`.
    fn render_block(&self, _ctx: &mut dyn HookContext, _block: &Block<'_>)
        -> Option<Result<(), Error>> { None }

    /// Called for every inter-document cross-reference, and for local ones
    /// whose ID the document doesn't define. `None` keeps the default output.
    fn resolve_xref(&self, _target: &str, _local: bool) -> Option<ResolvedLink> { None }
}

pub trait HookContext {
    fn write_html(&mut self, html: &str) -> Result<(), Error>;
    /// Render the current block as acdc normally would, into the output.
    fn render_default(&mut self) -> Result<(), Error>;
    /// The same, into a string, so a template can embed it.
    fn render_default_to_string(&mut self) -> Result<String, Error>;
    /// A document attribute's value at this point in the document.
    fn attribute(&self, name: &str) -> Option<String>;
}

pub struct ResolvedLink {
    pub url: String,
    /// Link text for cross-references that have none of their own.
    pub text: Option<String>,
}

impl Processor<'_> {
    pub fn with_hooks(self, hooks: Arc<dyn RenderHooks>) -> Self;
}
```

Every method has a default that declines, so the trait can grow without
breaking implementers. The template engine stays in the application; acdc only
sees a trait.

In `acdc-converters-core`, the block hook needs one new default method on
`Visitor`:

```rust
fn intercept_block(&mut self, traversal: &mut TraversalContext<'doc>, block: &'doc Block<'doc>)
    -> Result<bool, Self::Error> { Ok(false) }
```

`TraversalContext::visit_block` offers each block (except attribute entries and
comments) to `intercept_block` before dispatching it. The existing `match`
moves into a new `TraversalContext::dispatch_block`, which `render_default`
uses to render without re-entering the hook. Because this lives in the shared
dispatch, other backends could implement hooks the same way later.

## Prototype

Built against `main` at `7d533021`.

| File | Change |
|---|---|
| `converters/core/src/visitor.rs` | `Visitor::intercept_block`, default `Ok(false)` |
| `converters/core/src/document_attributes.rs` | `visit_block` offers blocks to `intercept_block`; `dispatch_block` holds the existing `match` |
| `converters/html/src/hooks.rs` (new) | `RenderHooks`, `HookContext`, `ResolvedLink`, and the `HookContext` implementation |
| `converters/html/src/lib.rs` | `Processor::with_hooks`; hooks carried into each conversion |
| `converters/html/src/html_visitor.rs` | `intercept_block` calls `render_block` |
| `converters/html/src/inlines.rs` | `render_xref` calls `resolve_xref` for inter-document targets and for local IDs missing from `references` |

All 998 tests in `acdc-converters-html` and `acdc-converters-core` pass, and
pedantic clippy is clean for both crates.

What it produced on a small test site:

| Source | Output with the site's hooks |
|---|---|
| `xref:guide/install.adoc[]` | `<a href="/guide/install/">Installing Widget</a>` |
| `xref:guide/install.adoc#prereqs[]` | `<a href="/guide/install/#prereqs">Prerequisites</a>` |
| `xref:guide/install.adoc#prereqs[the prerequisites]` | Explicit text kept |
| `<<knuth84>>`, ID defined on another page | `<a href="/references/#knuth84">[Knuth 1984]</a>` |
| `NOTE:` admonition | acdc's own admonition HTML, wrapped in a theme `<div>` |
| Admonitions inside a list item, an AsciiDoc table cell and an example block | All wrapped: nested blocks go through the same dispatch |

## Overhead

14,000 pages (a real 140-page site copied 100 times), highlighting off so it
doesn't hide the cost, single-threaded, best of three, two separate runs:

| Variant | Run 1 | Run 2 |
|---|---|---|
| No hooks installed | 1.449 s | 1.510 s |
| Hooks installed, declining everything (282,800 block calls) | 1.484 s | 1.471 s |
| Hooks resolving links and wrapping admonitions | 1.514 s | 1.500 s |

The differences are within run-to-run noise. With no hooks installed, the only
added cost is one `Option` check per block.

## Findings and open questions

1. **`resolve_xref` should receive the reference's source file.** A relative
   target like `../index.adoc` resolves against the file containing the xref,
   which may be an included file in another directory. The prototype passes only
   the target string, which forces the application to install per-page hooks
   and still breaks for xrefs inside includes. I'd suggest passing a small
   request struct with the target, `local`, and the resolved source file,
   which acdc already tracks for `ParseResult::source_location`.
2. **String rendering.** `render_default_to_string` uses a capture sub-visitor,
   like the existing highlighted-link code in `lib.rs`, copying the
   substitution, section-style and section-title state. A shared helper would
   be better than a second copy of that logic.
3. **Declined links stay silent.** When the hook declines, acdc writes its default
   output (`nope.html`) without a warning. That's fine for my use, since I
   validate links separately, but it's worth deciding deliberately.
4. **Scope.** The prototype covers blocks and cross-references only. Natural
   follow-ups are inline overrides, an asset-URL resolver for images and media,
   caller-chosen anchor IDs for index terms, and rendering a document subtree
   with document-wide context (for splitting books into chapter pages). These can
   be added later as default methods without breaking anything.
5. **Rebasing.** `parser-model-refactor` changes `TraversalContext::visit_block`'s
   signature, so I'd rebase the patch onto that branch if you'd rather land it
   after the refactor.

I'm happy to open a draft PR with the prototype, or to adjust the design first.
