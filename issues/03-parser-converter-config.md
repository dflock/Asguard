# #3: Explicit parser and converter configuration

**Milestone:** M1 · **Depends on:** [#1](01-workspace.md), [#2](02-site-config-and-profiles.md) · **Plan:** §3 Parser and converter configuration

## Why

acdc's library defaults (`Secure`) are wrong for an SSG, so every setting is explicit and documents can't override the locked ones.

## Scope

- Parser `Unsafe` with the site include provider; converter `Unsafe`, embedded.
- Locked attributes (`with_attributes`) and defaults (`with_defaults`) exactly as in the plan's table, including `data-uri!` and `docinfodir`.
- `CompatibilityMode::Asciidoctor`, unknown block-macro warnings on, include budget from `site.toml`.
- `SOURCE_DATE_EPOCH` for reproducible builds.
- One `Converter` per rayon thread; shared `Send + Sync` registrations.

## Done when

- A test page that tries to override each locked attribute keeps the site's value.
- Two builds with the same `SOURCE_DATE_EPOCH` produce identical output.
