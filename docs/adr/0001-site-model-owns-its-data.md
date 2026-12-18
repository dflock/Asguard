# The Site Model owns its data

The Site Model holds owned values (strings, IDs, paths), never references into acdc's parsed Documents, which are kept separately for rendering. Borrowing from the Documents would be a little less code at first. Owning lets Asguard drop and re-parse Documents on sites too large to keep every one in memory (about 126 KiB per page in the spike), rebuild one Page incrementally without invalidating the rest, and feed the dev server from an in-memory overlay. It also isolates the Site Model from acdc's still-changing AST.

## Consequences

- Indexing copies what it needs out of each Document: titles, anchors, attributes, references and summaries. Anything not copied is unavailable to listings and templates without the Document.
- Rendering still needs the Document. The Site Model never replaces it, so a Page's HTML can always be rebuilt from its source.
