# #9: Embedded rendering into layouts

**Milestone:** M1 · **Depends on:** [#3](03-parser-converter-config.md), [#7](07-header-metadata.md) · **Plan:** §5 Rendering, §4 Head and footer content, Source blocks

**Status:** implemented (2026-12-28) in `asguard build` (`asguard_render::build`, `layouts`), `asguard_core::docinfo`, and the `output` and `theme` settings; reference in `docs/layouts.md`. Until #13, output paths mirror the Content Folder, and Static Files are copied too. On a copy of `refs/content` with the migrated site's `site.toml`, all 139 Pages render; the 4 errors left are content problems for #11.

## Why

This is the first end-to-end build: Page HTML inside a MiniJinja layout.

## Scope

- Embedded conversion per Page; layout chosen by `:page-layout:`, then the default.
- MiniJinja environment with the layout lookup order (site, theme).
- Docinfo read by Asguard (shared and private) and placed in head, header and footer.
- Highlighting with `highlight-css=class`; write `acdc-highlight.css` into the output.

## Done when

- Every Page in `refs/content` renders to a file with no errors.
