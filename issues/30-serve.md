# #30: `asguard serve`

**Milestone:** M4 · **Depends on:** [#9](09-render-and-layouts.md) · **Plan:** §6 Dev server

## Why

Writing needs a fast preview; the overlay and include-graph rebuilds come after v1.

## Scope

- axum static server with `notify` watching; full rebuild on change; live reload.

## Done when

- Saving a Page shows the change in the browser within a second or two on this site.
