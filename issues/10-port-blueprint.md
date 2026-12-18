# #10: Port the `blueprint` theme

**Milestone:** M1 · **Depends on:** [#9](09-render-and-layouts.md), [S1](spikes/S1-blueprint-in-minijinja.md) · **Plan:** §0 Profiles, theme and preview

## Why

The site's own theme is the first theme, and the real test of the template data model.

## Scope

- Port the 28 templates to MiniJinja and implement the custom filters found in S1.
- Replace `{% assets %}` with plain links to copied files.
- Commit the generated icon sprite sheet as a theme Asset.
- Copy theme assets unchanged; no bundling or fingerprinting.
- The theme lives with the site, not in Asguard.

## Done when

- The article, page and review layouts look right on one Page each.
- Listing templates may stub data until M3.
