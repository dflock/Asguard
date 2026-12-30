# #1: Workspace, acdc pin and CI

**Milestone:** M1 · **Depends on:** none · **Plan:** §3 Architecture, §6

## Why

Everything else builds on a workspace that is reproducible from a fresh clone and gives early warning of acdc API churn.

## Scope

- Cargo workspace at the repository root with `core`, `render` and `cli` crates; `spike/` stays outside it.
- acdc crates from one pinned git revision; `[patch]` pointing at `refs/acdc` for local experiments, off by default.
- Licence `MIT OR Apache-2.0`, with both licence files.
- CI: build, test, clippy and fmt on the pinned revision; a job that builds against acdc `main`; musl target `x86_64`. Checks run locally; the workflows run only by hand (2026-12-27).
- Minimum Rust 1.99: `acdc-parser` declares 1.88, but the converters declare 1.99 (raised from 1.98 on 2026-12-30, when the pin moved to `a380ab9`).

## Done when

- `cargo build` works from a fresh clone with no `refs/` checkout.
- The acdc-`main` job runs and reports failures without blocking `main`.
