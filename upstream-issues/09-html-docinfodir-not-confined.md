# html: `docinfodir` isn't confined to the base directory in `Safe` and `Server` modes

**Type:** bug, Asciidoctor difference · **Crate:** `acdc-converters-html`

## Summary

In `Safe` and `Server` modes, a document can set `docinfodir` to a directory
outside its own, and acdc reads docinfo files from there without a warning.
Asciidoctor confines those reads to the base directory in both modes.

Only the fixed docinfo file names are read (`docinfo.html`,
`<docname>-docinfo.html` and the header and footer variants), so the exposure is
limited. #576 fixed the same kind of problem for custom stylesheets.

Checked on `main` at `c09d018db` (2026-12-13).

## Example

`outside/docinfo.html` sits next to a `site/` folder, and `site/page.adoc` is:

```asciidoc
= Page
:docinfo: shared
:docinfodir: ../outside

Text.
```

Is `outside/docinfo.html` in the standalone output?

| Safe mode | acdc | Asciidoctor |
|---|---|---|
| `unsafe` | yes | yes |
| `safe` | yes, no warning | no, with a warning |
| `server` | yes, no warning | no, with a warning |
| `secure` | no | no |

An absolute `docinfodir` gives the same results. The Asciidoctor column is from
Asciidoctor.js 2.2.9 (Asciidoctor 2.0.23). Its warning is
`path has illegal reference to ancestor of jail; recovering automatically`.

`resolve_docinfo_dir` (`converters/html/src/docinfo.rs`) joins the value to the
source directory, or uses it directly if it's absolute, without checking the safe
mode.

## Proposal

In `Safe` and `Server` modes, refuse docinfo paths outside the base directory
with a structured warning, as #576 does for stylesheets. Until then, an
application can lock the directory with a caller attribute
(`-a docinfodir=...`), which works today.
