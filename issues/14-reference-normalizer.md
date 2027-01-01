# #14: Reference resolver for xref URLs

**Milestone:** M2 · **Depends on:** [#13](13-urls.md), [#12](12-site-model.md) · **Plan:** §4 Cross-page xrefs

**Status:** implemented (2027-01-01) in `asguard_core::xrefs`, with a resolver on the render phase's converters (`docs/urls.md`, "Links between Pages"). On the converted site, all 22 file xrefs resolve to their target's Site Model URL, including the one in a Partial. The spike's 24 also counted links already written as URLs. Links to posts get Pelican's URLs with #19. Decided while doing this: the migration now writes targets in a Partial relative to the Partial, as the plan says, not relative to the including Page; targets that don't resolve keep acdc's default until #15 reports them; `:xrefstyle:` across Pages is post-v1; `<<other.adoc>>`, which acdc treats as a local ID, names the Page, as in Asciidoctor.

## Why

Relative xrefs, including those inside includes, must become the target's real URL. acdc's conversion-time resolver (#649) does this without an extension registry. A reference normalizer was the original plan, but it needs a registry, and a registry turns off acdc's compact storage (1.7× the memory).

## Scope

- A `reference_resolver` on the converter options. It resolves the target against the file the xref is written in: the page, or the last file in `xref.location().start().include_chain()`. Then it looks the result up in the Site Model.
- The current page in a thread-local set before each conversion. Building a `Converter` per page (3.4 µs) is the alternative.
- Aliases once #27 exists.
- Empty link text filled with the target's title or reftext from the Site Model. Author-written text wins.
- Local targets the page doesn't define (`<<knuth84>>`) resolve to the page that defines them, if exactly one does.
- Not covered: links between book chunks, because the chunk keeps the whole book's catalog. That's post-v1.

## Done when

- `xref:../tech/foo.adoc[text]` from inside a Partial in another folder links to `/blog/…/foo/`.
- All 24 migrated `{filename}` links on the site resolve to Pelican's URLs, as `spike/src/bin/recheck7.rs` showed.
