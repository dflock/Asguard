# #11: Pelican migration script

**Milestone:** M1 · **Depends on:** none · **Plan:** §0 Content migration

## Why

Content stays portable AsciiDoc, so Pelican-isms are converted once rather than supported forever.

## Scope

- `tools/migrate-pelican/`: a throwaway script run on a branch of the site repository.
- Metadata mapping as in plan §0, including `:revdate:` and the site-default author.
- `link:{filename}…[text]` to `xref:…[text]`; `{static}/…` to root-relative paths; `{slug}` in paths to `{page-slug}`.
- Copy the two includes from outside the repository (`simple-readability.css`, `update-eget.sh`) into `includes/`; fix or remove the two missing playlists. The two in the repository (`opml2adoc.py`, `plugins/extract_asciidoc_toc/`) stay, because the include sandbox is the Site Directory.
- Leave `cv.html` and `enumbers.html` as Static Files.

## Done when

- After the script, no Pelican metadata keys or `{filename}`/`{static}` references remain.
- The readiness counts drop to the heading-level warnings, the 5 known unresolved references and `{fn-subl}`.
