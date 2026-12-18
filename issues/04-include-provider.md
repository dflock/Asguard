# #4: Site include provider

**Milestone:** M1 · **Depends on:** [#3](03-parser-converter-config.md) · **Plan:** §4 Includes and the site include provider

## Why

The provider is both the sandbox and the source of the include graph. The spike's version (`spike/src/provider.rs`) works; this makes it production code.

## Scope

- Port `SiteIncludes`: record every read (found or not), canonicalize, refuse anything outside the site root, symlinks included.
- Report sandbox refusals from the provider's own records, with the reason (acdc's warning drops it, upstream #623).
- Size-limit and budget errors that suggest `tag=` or `lines=` and name the `site.toml` key.
- Remote includes stay unsupported in v1.

## Done when

- The spike's `fixtures/sandbox` cases all behave as in `spike/RESULTS.md` §4.
- A refused include is reported at the include line, with the resolved path and the reason.
