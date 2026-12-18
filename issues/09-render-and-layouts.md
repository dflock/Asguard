# #9: Embedded rendering into layouts

**Milestone:** M1 · **Depends on:** [#3](03-parser-converter-config.md), [#7](07-header-metadata.md) · **Plan:** §5 Rendering, §4 Head and footer content, Source blocks

## Why

This is the first end-to-end build: Page HTML inside a MiniJinja layout.

## Scope

- Embedded conversion per Page; layout chosen by `:page-layout:`, then the default.
- MiniJinja environment with the layout lookup order (site, theme).
- Docinfo read by Asguard (shared and private) and placed in head, header and footer.
- Highlighting with `highlight-css=class`; write `acdc-highlight.css` into the output.

## Done when

- Every Page in `refs/content` renders to a file with no errors.
