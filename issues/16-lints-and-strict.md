# #16: Undefined-attribute warnings, inline-macro lint, `--strict`

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md), [#6](06-diagnostics.md) · **Plan:** §4 The build as a validator

## Why

acdc reports undefined attribute references in body text with `attribute-missing=warn` (#621, fixed by #637), but not unknown inline macros.

## Scope

- Undefined attributes: set `attribute-missing=warn` (#3) and surface acdc's located `MissingAttribute` warnings. No Asguard lint needed.
- Unknown inline-macro names.
- `--strict` promotes recovered content and undefined attributes to errors.

## Done when

- `{fn-subl}` (used before it is defined) is reported; an escaped reference isn't.
- `{num_threads}` in `hyperfine.adoc` and `{content-goes-here}` are reported. The migration escapes them if they're meant literally.
