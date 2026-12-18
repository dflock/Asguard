# #6: Diagnostics, JSON logs and failure level

**Milestone:** M1 · **Depends on:** [#1](01-workspace.md) · **Plan:** §4 The build as a validator

## Why

The build is a validator, so diagnostics are a product feature: file, line and include chain for everything.

## Scope

- One diagnostic type for acdc warnings, provider records and Asguard's own checks.
- miette rendering with source snippets and include chains via `source_location`.
- `--log-format json`: one object per diagnostic.
- `--failure-level error|warn|none` and `failure_level` in `site.toml`; output is written either way.
- Read warnings from the parse result, not logs.

## Done when

- A warning inside an included file shows both the include line and the line in the Partial.
- The JSON output is stable enough to test against.
