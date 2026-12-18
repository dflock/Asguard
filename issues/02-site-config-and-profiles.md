# #2: `site.toml` and Profiles

**Milestone:** M1 · **Depends on:** [#1](01-workspace.md) · **Plan:** §0 Profiles, §4 Conditionals

## Why

Pelican's two config files become one `site.toml` with Profiles. A Profile sets attributes and overrides settings, and Profiles combine.

## Scope

- Load and validate `site.toml`, with located errors for unknown keys.
- `[profiles.<name>]` with `attributes` and setting overrides; `--profile a,b` applies them in order.
- Built-in `draft` Profile behaviour (publish Drafts) and the `publish` example (https site URL, Feeds, sitemap).
- The Profile names in use become part of every Page's build key.

## Done when

- `--profile publish` changes the site URL and turns on Feeds without editing `site.toml`.
- Conflicting overrides resolve in the order given, and the docs say so.
