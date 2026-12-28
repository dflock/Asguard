# #4: Site include provider

**Milestone:** M1 · **Depends on:** [#3](03-parser-converter-config.md) · **Plan:** §4 Includes and the site include provider

**Status:** implemented (2026-12-28) in `asguard_core::includes`; tests in `crates/core/tests/includes.rs`, with the spike's sandbox fixture. The sandbox is the Site Directory (where `site.toml` is), not the Content Folder, decided 2026-12-28 so literate docs can include real source from the repository. On the author's repository: 35 includes load, 2 are missing and 2 are refused (the CSS file and `update-eget.sh`, which are outside it). The dev server's in-memory overlay comes with #30.

## Why

The provider is both the sandbox and the source of the include graph. The spike's version (`spike/src/provider.rs`) works; this makes it production code.

## Scope

- Port `SiteIncludes`: record every read (found or not), canonicalize, refuse anything outside the site root, symlinks included.
- Report sandbox refusals with the reason. acdc now keeps the provider's error in the warning (#623 fixed), so the reason comes from there.
- Size-limit and budget errors that suggest `tag=` or `lines=` and name the `site.toml` key.
- Remote includes stay unsupported in v1.

## Done when

- The spike's `fixtures/sandbox` cases all behave as in `spike/RESULTS.md` §4.
- A refused include is reported at the include line, with the resolved path and the reason.
