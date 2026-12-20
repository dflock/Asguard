# #14: Reference resolver for xref URLs

**Milestone:** M2 · **Depends on:** [#13](13-urls.md), [#12](12-site-model.md) · **Plan:** §4 Cross-page xrefs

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
