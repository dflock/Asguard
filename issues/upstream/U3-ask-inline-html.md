# U3: Ask for a way to render inlines on their own

**Type:** upstream conversation (no Asguard code) · **When:** Post-v1, when a Page title needs HTML

## Why

Listings, menus, breadcrumbs and Feeds show Page titles outside the Page. acdc renders inlines only inside a document's frame: subtree rendering takes sections and runs of blocks, and `HtmlRenderHost::title` works only inside a block renderer. The functions that render inlines are `pub(crate)`. Spike S2 (`spike/RESULTS.md` §14) found that v1 doesn't need title HTML. No title on the author's site has inline formatting, and plain text from `InlineTextTransform` matches acdc's heading HTML. A title with `code` or emphasis would need it.

## Steps

- Ask for a public entry point on the HTML converter that renders a `ContentRef` from a document as HTML. The document's attributes and references should apply, with an option to render links and xrefs as their text, as `toc_mode` does in the TOC. Without that option, a title inside a Listing's `<a>` nests links. The same option could leave out footnote references and anchors.
- In the same conversation, check whether an attribute set in the header below the title should resolve in the title (`= {product} Guide` then `:product: X`). acdc leaves `{product}`. Confirm what Asciidoctor does first; the local Asciidoctor doesn't run.
- Until then, the fallback is to parse a one-line document of the title and its header attributes, convert it without `embedded`, and take the `<h1>`. On the site, that matched the full page's heading for all 139 titles.
