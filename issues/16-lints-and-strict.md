# #16: Undefined-attribute and inline-macro lints, `--strict`

**Milestone:** M2 · **Depends on:** [#12](12-site-model.md), [#6](06-diagnostics.md) · **Plan:** §4 The build as a validator

## Why

acdc doesn't report undefined attribute references in body text (upstream #621) or unknown inline macros.

## Scope

- Undefined-attribute lint using `CompatibilityMode::attribute_references` over text nodes, with attribute state from `TraversalContext`.
- Ignore escaped references (`\{name}`) by checking the source at the node's location.
- Unknown inline-macro names.
- `--strict` promotes recovered content and undefined attributes to errors.

## Done when

- `{fn-subl}` (used before it is defined) is reported; an escaped reference isn't.
