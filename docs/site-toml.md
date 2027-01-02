# `site.toml`

A site has one `site.toml`, in the Site Directory (`--site <DIR>`, default the current directory), usually the root of the site's repository. Includes can read any file inside the Site Directory, symlinks resolved, and nothing outside it. An unknown key is an error, reported with its line and column. Later issues add their own settings (Listings, Menus, Redirect Rules).

## Settings

| Key | Type | Default | Meaning |
|---|---|---|---|
| `title` | string | required | The site title. Documents get it as `site-title`. |
| `content` | string | `content` | The Content Folder, relative to the Site Directory and inside it. It must exist. |
| `output` | string | `output` | The Output Folder, where `asguard build` writes the site, relative to the Site Directory and inside it. It can't be the Site Directory, and it can't overlap the Content Folder. Asguard never deletes anything in it. |
| `theme` | string | none | The Theme folder, relative to the Site Directory and inside it, also once symlinks are followed. Its `templates/` folder holds layouts, after the site's own `templates/`, and its `static/` folder holds Assets, copied to `theme/` in the Output Folder. See `docs/layouts.md`. |
| `static` | list of patterns | empty | Static folders besides `static/`: everything in them is published as it is. See `docs/content-folder.md`. |
| `partials` | list of patterns | empty | Partial folders besides `partials/`: AsciiDoc files in them are include-only. |
| `ignore` | list of patterns | empty | Files and folders in the Content Folder that aren't part of the site. |
| `timezone` | string | `UTC` | The IANA time zone, such as `America/Vancouver`, for dates without an offset. Asguard has its own copy of the time zone database, so builds don't depend on the machine. |
| `author` | string | none | The author of Pages whose header names none. |
| `url` | string | none | The absolute site URL, `http://` or `https://`, with no query or fragment. A trailing `/` is added. Documents get it as `site-url`. Without it, links are root-relative and no Feeds or sitemap are written. |
| `publish_drafts` | boolean | `false` | Write Drafts to the Output Folder. Without it, Drafts are rendered for their diagnostics but not written. The `draft` Profile sets it. |
| `feeds.enabled` | boolean | on when `url` is set | Write Feeds. `true` without `url` is an error. |
| `sitemap.enabled` | boolean | on when `url` is set | Write the sitemap. `true` without `url` is an error. |
| `includes.max_total_bytes` | integer | 67108864 (64 MiB) | The most bytes of included content one Page can read. A document can't raise it. |
| `failure_level` | string | `error` | When diagnostics make the exit status non-zero: `error`, `warn` (or `warning`) or `none`. Output is written either way. `--failure-level` overrides it. See `docs/diagnostics.md`. |
| `strict` | bool | `false` | Make recovered content, undefined attributes, unknown inline macros and Tags or Categories spelt two ways errors. `--strict` turns it on. See `docs/diagnostics.md`. |
| `words_per_minute` | integer | `250` | The reading speed for `page.reading_minutes`: Word Count divided by this, rounded up. Must be at least 1. |
| `html_variant` | string | `standard` | The HTML acdc writes: `standard` (Asciidoctor's) or `semantic` (semantic HTML5, like Asciidoctor's `html5s` backend). Choose the one the Theme's CSS was written for. |
| `url_style` | string | `indexify` | How a URL ends when its pattern gives no ending: `indexify` (`/guide/install/`), `html` (`/guide/install.html`) or `drop` (`/guide/install`). See `docs/urls.md`. |
| `page_url` | string | `/{folder}/{slug}` | The URL pattern for Pages outside a Collection. See `docs/urls.md`. |
| `static_urls` | table | empty | Static File URLs that aren't their paths: a file, or a folder ending in `/`, to a root-relative URL. A Profile's table replaces this one. See `docs/urls.md`. |
| `collections.<name>` | table | none | A Collection: the Pages under one folder, with their own URL pattern and order. See "Collections" below. Not in a Profile. |
| `extra` | table | empty | Settings for the Theme, which layouts see as `site.extra`. Asguard doesn't read them. A Profile's `extra` replaces the same top-level keys. See `docs/layouts.md`. |
| `attributes` | table | empty | AsciiDoc attributes for every Page. `_attributes.adoc` files and documents can override them; see `docs/attributes.md`. |
| `profiles.<name>` | table | none | A Profile (below). |

Attribute values are strings. `true` sets an attribute with an empty value, `false` unsets it, and numbers are written as text. Values go into Pages as written, as with Asciidoctor's `-a`: a `<` or `&` in a value is HTML, not text.

Asguard sets some attributes itself, and documents can't change them:

- `env=site`, `env-site`, `site-gen=asguard`, `site-gen-asguard` and `experimental` are set.
- `site-title` and `site-url` come from `title` and `url`. Without `url`, `site-url` is unset.
- `data-uri` is unset, because acdc reads its images without the include sandbox.
- `docinfodir` is `docinfo`, in the site directory. Asguard reads docinfo itself (`docs/layouts.md`).

These names can't be set in `site.toml`, nor can the built-in page attributes (`page-url` and others), `allow-uri-read` or `skip-front-matter`. Asguard also sets these defaults, which a site or document can change: `attribute-missing=warn`, `docinfo=shared` and, with highlighting, `source-highlighter=giallo` and `highlight-css=class`.

## Collections

A Collection is every Page under one folder of the Content Folder, at any depth, such as a blog's posts. Its Pages take their URLs from its `permalink` instead of `page_url`, and the Site Model keeps them in its `sort` order:

| Key | Type | Default | Meaning |
|---|---|---|---|
| `folder` | string | required | The folder in the Content Folder, such as `posts` or `posts/`. It must exist. Two Collections can't share Pages, so neither folder can be inside the other. |
| `permalink` | string | required | The URL pattern for its Pages. It can use `{year}`, `{month}`, `{day}` and `{collection}` as well as `page_url`'s placeholders. See `docs/urls.md`. |
| `sort` | string | `pubdate` | The date its Pages are sorted by, newest first: `pubdate`, `draftdate` or `revdate`. Pages without that date come last, in path order. |

A name uses lowercase letters, digits, `-` and `_`, and starts with a letter or digit. Templates see it as `page.collection`. Collections are the same in every build, so a Profile can't set them. Feeds and archives for a Collection come later (#23, #22).

## Profiles

A Profile is a `[profiles.<name>]` table that holds any of the settings above except `profiles` and `collections`. Its `attributes` are locked: a document can't override them. A name uses lowercase letters, digits, `-` and `_`, and starts with a letter or digit.

`--profile a,b` (or `-p a -p b`) applies the Profiles in the order given, on top of the base settings:

- A setting set by a later Profile replaces the same setting from an earlier one. `--profile a,b` and `--profile b,a` can give different results.
- An attribute set by a later Profile replaces the same attribute from an earlier one. Attributes that only one Profile sets are kept.
- A name given twice is applied twice, in its places in the list.
- An unknown name is an error that lists the defined Profiles.

The `draft` Profile always exists. It sets `publish_drafts = true` and the locked attribute `draft`, so `ifdef::draft[]` content appears only in draft builds. A `[profiles.draft]` table adds to it, applied after the built-in settings.

The Profiles applied are part of every Page's build key, so a cached Page is never reused across different Profiles.

`asguard config` prints the settings with the Profiles applied.

## Example

The author's site: a local preview by default, and `--profile publish` for the published build.

```toml
title = "duncan\u00ADlock\u00AD.net"
url = "http://duncanlock.test"
static = ["images", "extras", "files"]
partials = ["includes"]
ignore = ["stats", "data", "vectors", "draft-posts", "*.gnumeric"]
url_style = "html"

[static_urls]
"extras/" = "/"
"extras/keybase.txt" = "/.well-known/keybase.txt"

[collections.blog]
folder = "posts"
permalink = "/blog/{year}/{month}/{day}/{slug}/"

[feeds]
enabled = false

[sitemap]
enabled = false

[profiles.publish]
url = "https://duncanlock.net"
feeds.enabled = true
sitemap.enabled = true
```

`asguard config --profile publish,draft` shows a build of the published site with Drafts.
