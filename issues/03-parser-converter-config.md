# #3: Explicit parser and converter configuration

**Milestone:** M1 · **Depends on:** [#1](01-workspace.md), [#2](02-site-config-and-profiles.md) · **Plan:** §3 Parser and converter configuration

**Status:** implemented (2026-12-27). `asguard_core::parse::parser_options` and `asguard_render::Processor`; tests in `crates/render/tests/configuration.rs`. acdc reads `SOURCE_DATE_EPOCH` itself. Left for later: the include provider (#4; `Processor::page_options` takes the loader), rayon threads (with the pipeline), CLI `-a` (#8), `docinfo` and `highlight-style` defaults (#9 and the theme), `skip-front-matter` (#11, if needed).

## Why

acdc's library defaults (`Secure`) are wrong for an SSG, so every setting is explicit and documents can't override the locked ones.

## Scope

- Parser `Unsafe` with the site include provider; converter `Unsafe`, embedded.
- Locked attributes (`with_attributes`) and defaults (`with_defaults`) exactly as in the plan's table, including `data-uri!` and `docinfodir`.
- `CompatibilityMode::Asciidoctor`, unknown block-macro warnings on, include budget from `site.toml`.
- `with_conceal_paths(true)`; `attribute-missing=warn` as a default; `source-highlighter=giallo` as a default (any other name warns on every page since acdc #632).
- `SOURCE_DATE_EPOCH` for reproducible builds.
- One `Converter` per rayon thread; shared `Send + Sync` registrations.
- No extension registry unless the site has site macros (none in v1), so parses use compact storage.

## Done when

- Output contains no build-machine paths (`docdir`, `docfile`, `user-home`).
- A page with a source block and no highlighter attribute builds with no warnings.
- A test page that tries to override each locked attribute keeps the site's value.
- Two builds with the same `SOURCE_DATE_EPOCH` produce identical output.
