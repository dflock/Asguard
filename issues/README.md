# Asguard v1: issues and spikes

The work for v1 (plan v5, §0 and §7): replace Pelican on the author's site. Terms follow `GLOSSARY.md`.
Each issue lists what it depends on. Spikes are time-boxed questions that block one issue each.

## Spikes

- [S1](spikes/S1-blueprint-in-minijinja.md): Can `blueprint` run in MiniJinja? (blocks #10) **Done:** yes, with two template edits
- [S2](spikes/S2-standalone-inline-html.md): Rendering inline content on its own as HTML (blocks #22) **Done:** titles are plain text in v1; summary rule decided
- [S3](spikes/S3-pelican-slugs.md): Do Pelican-compatible slugs come out identical? (blocks #21) **Done:** the `slug` crate matches every Tag and Category
- [S4](spikes/S4-word-count.md): Word Count from a Document (blocks #18) **Done:** a walk over the Document; whitespace tokens with a letter or digit
- [S5](spikes/S5-extension-render-cost.md): Is rendering slower with an extension registry? (blocks nothing) **Done:** any registry, even an empty one, makes rendering 10–20% slower and memory 81% higher; v1 uses no registry

## M1: every Page renders

- [#1](01-workspace.md): Workspace, acdc pin and CI
- [#2](02-site-config-and-profiles.md): `site.toml` and Profiles (after #1)
- [#3](03-parser-converter-config.md): Explicit parser and converter configuration (after #1, #2)
- [#4](04-include-provider.md): Site include provider (after #3)
- [#5](05-discovery.md): Discovery of Pages, Partials, Site Files and Static Files (after #2)
- [#6](06-diagnostics.md): Diagnostics, JSON logs and failure level (after #1)
- [#7](07-header-metadata.md): Header metadata (after #3)
- [#8](08-attribute-cascade.md): Attribute cascade (after #3, #5)
- [#9](09-render-and-layouts.md): Embedded rendering into layouts (after #3, #7)
- [#10](10-port-blueprint.md): Port the `blueprint` theme (after #9, S1)
- [#11](11-migrate-pelican.md): Pelican migration script

## M2: Site Model and validation

- [#12](12-site-model.md): Owned Site Model and Indexing (after #7, #5)
- [#13](13-urls.md): URL computation (after #12)
- [#14](14-reference-normalizer.md): Reference resolver for xref URLs (after #13, #12)
- [#15](15-validation-check.md): Validation and `asguard check` (after #12, #13, #6)
- [#16](16-lints-and-strict.md): Undefined-attribute warnings, inline-macro lint, `--strict` (after #12, #6)
- [#17](17-index-json.md): `asguard index --json` (after #12)
- [#18](18-word-count.md): Word Count and reading time (after #12, S4)

## M3: Collection and Listings

- [#19](19-blog-collection.md): Blog Collection and permalinks (after #13)
- [#21](21-taxonomies-slugs.md): Pelican-compatible slugs, Categories and Tags (after #19, S3)
- [#22](22-listings.md): Declared Listings (after #19, #21, S2)
- [#23](23-feeds.md): Feeds (after #22)
- [#24](24-menus.md): Menus (after #13)
- [#25](25-template-data.md): Template data, and the stats layout and charts (after #12, #18, #10)
- [#26](26-sitemap.md): Sitemap (after #13, #2)
- [#31](31-series-related.md): Series in the theme, and Related Pages (after #19, #21, #25). Was #20

## M4: redirects and cutover

- [#27](27-aliases-redirect-rules.md): Aliases and Redirect Rules (after #13)
- [#28](28-htaccess-block.md): Generated block in `.htaccess` (after #27)
- [#29](29-url-baseline-check-previous.md): URL baseline and `asguard check --previous` (after #13, #26)
- [#30](30-serve.md): `asguard serve` (after #9)
- [#32](32-cutover.md): Cutover (after #15, #22, #23, #26, #28, #29, #31)

## Upstream

- [U1](upstream/U1-offer-xref-resolver.md): Offer to write the xref resolver **Done upstream:** #649
- [U2](upstream/U2-ask-compact-storage-extensions.md): Ask about compact storage for parses with extensions (post-v1, with site macros)
- [U3](upstream/U3-ask-inline-html.md): Ask for a way to render inlines on their own (post-v1, when a title needs HTML)
