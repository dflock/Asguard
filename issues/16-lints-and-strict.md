# #16: Undefined-attribute warnings, inline-macro lint, `--strict`

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md), [#6](06-diagnostics.md) · **Plan:** §4 The build as a validator

**Status:** implemented (2027-01-01). `attribute-missing=warn` was already set by #3, so acdc's `missing-attribute` warnings were already reported. Indexing now records text that looks like an inline macro acdc left as text, and the checks report it as `unknown-inline-macro`. `--strict`, or `strict` in `site.toml` or a Profile, makes undefined attributes, unknown inline macros and acdc's recovered-content kinds errors (`docs/diagnostics.md`, "Strict mode"). The migration escapes references to attributes nothing defines. On the converted site, `{fn-subl}` is reported; `{num_threads}` and `{{content-goes-here}}` are now escaped in the worktree. The lint found three `image::` lines that are shown as text, in the two better-figures posts, because the block title above each wraps onto a second line. Decided while doing this: monospace spans aren't linted; unknown inline macros are warnings, which strict mode makes errors; a block macro inside a paragraph gets its own message; the advice for showing one as text is a `+…+` passthrough, because a backslash stays visible for a macro acdc doesn't know. acdc has no public way to ask whether a warning is recovered content (only `source_recovery()`, the first), so Asguard lists those kinds itself.

## Why

acdc reports undefined attribute references in body text with `attribute-missing=warn` (#621, fixed by #637), but not unknown inline macros.

## Scope

- Undefined attributes: set `attribute-missing=warn` (#3) and surface acdc's located `MissingAttribute` warnings. No Asguard lint needed.
- Unknown inline-macro names.
- `--strict` promotes recovered content and undefined attributes to errors.

## Done when

- `{fn-subl}` (used before it is defined) is reported; an escaped reference isn't.
- `{num_threads}` in `hyperfine.adoc` and `{content-goes-here}` are reported. The migration escapes them if they're meant literally.
