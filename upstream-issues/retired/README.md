# Retired drafts

These drafts were written against acdc `7d533021` (2026-10-14). Upstream
`main` at `7921d373` (2026-12-03) made them unnecessary in their original form.
They are kept for reference and should not be filed.

| Draft | Why it is retired |
|---|---|
| `01-html-cache-syntect-sets` | Upstream replaced syntect with giallo. The giallo registry loads once per process (`converters/core/src/code/highlighting.rs`). The Cargo 1.98.1 build problem in its footnote (`acdc-mcp` and `chrono`) is fixed too. The patch no longer applies. |
| `02-html-render-hooks` | Superseded by upstream PR #504 ("feat: add an extensions mechanism"), which adds native block renderers and reference normalizers. The prototype can't be rebased: upstream rewrote the visitor layer and made the concrete visitors private. The remaining gaps are in `../02-pr504-extensions-feedback.md`. |
| `03-parser-unknown-macros-as-nodes` | Mostly covered by PR #504: registered block and inline macros keep their source location and original text. The remaining gap (validating unregistered macro names) is in `../02-pr504-extensions-feedback.md`. |
