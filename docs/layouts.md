# Layouts and `asguard build`

`asguard build` renders every Page and writes it into the Output Folder (`output` in `site.toml`, default `output/`). acdc converts the Page to HTML in embedded mode, with no `<html>`, `<head>` or title. `html_variant` in `site.toml` chooses Asciidoctor's HTML (`standard`, the default) or semantic HTML5 (`semantic`, like Asciidoctor's `html5s` backend). The Page's layout, a MiniJinja template, then wraps that HTML. The build also copies the Static Files, and the Theme's Assets, into the Output Folder.

Each Page is written to its URL's file, and each Static File is copied to its URL's file (see `docs/urls.md`). With the default settings, `posts/tech/foo.adoc` is written to `output/posts/tech/foo/index.html`, and `images/logo.svg` is copied to `output/images/logo.svg`. If two files would be written to one path, that's an `output-collision` error, and only the first is written. A Page is written again only when its HTML has changed. A Static File is copied again only when its size or modification time has changed. The copy gets the source's modification time. Asguard never deletes anything in the Output Folder.

A Theme's Assets are the files in its `static/` folder, such as CSS, fonts, scripts and images. They're copied unchanged to `theme/` in the Output Folder, so `themes/blueprint/static/css/main.css` is served at `/theme/css/main.css`, as in Pelican. There's no bundling or fingerprinting. A Page or Static File with the same output path replaces the Theme's Asset, so a site can replace one Asset without changing its Theme. Symlinks in `static/` follow the Content Folder's rules: one to a file inside the Site Directory is copied, and others are skipped with a `theme-symlink` warning.

A Draft (`:page-draft:`) is rendered like any Page, so its problems are reported, but it's written only when `publish_drafts` is on, as the `draft` Profile sets it: `asguard --profile draft build`. The summary line counts the Drafts it didn't write. An Unlisted Page (`:page-unlisted:`) is written as usual. A Draft written by an earlier draft build stays in the Output Folder until you delete it, because Asguard never deletes anything there.

Pages render in parallel. The diagnostics come out in path order, so two builds of the same site report the same thing.

## Choosing a layout

A Page names its layout with `:page-layout:`, for example `:page-layout: review`. Without one, it gets the `page` layout. Layout `review` is the template `review.html.jinja`, `review.html` or `review.jinja`, tried in that order. A theme can use whichever its author's editor likes, and a Pelican theme's file names work as they are. A folder should have only one of them: when it has more, the first is used, with a `duplicate-layout` warning.

Asguard looks for templates in these folders, in order, and the first folder with any of them wins, whatever its ending:

1. The site's `templates/` folder, in the Site Directory.
2. The Theme's `templates/` folder, when `site.toml` sets `theme`.

So a site's `review.jinja` replaces its Theme's `review.html.jinja`. `extends`, `include` and `import` name the exact file, such as `{% extends "base.html.jinja" %}`, and look for it in the same folders. So a site can replace one of its Theme's templates without copying the rest, but it must use that template's exact name: a site's `base.jinja` doesn't replace the Theme's `base.html.jinja`.

The Theme folder must be inside the Site Directory, so a clone of the site builds on its own. Templates are read only from inside the Site Directory. A Theme folder, `templates/` folder or template that leads outside it through a symlink isn't read: for the Theme folder that's a config error, and for a template it's a `layout-error`. Copy a Theme into the site rather than linking to it.

When neither folder has a `page` layout, Asguard uses a minimal one of its own. It gives a valid HTML page with the title, description, highlight stylesheet, docinfo and content. A `:page-layout:` that names no template is an `unknown-layout` error, and the Page gets `page` instead. A template that doesn't compile or that fails is a `layout-error`, located at the template's line. The Page isn't written, and the error is reported once, however many Pages use the template.

## Template variables

| Variable | Contents |
|---|---|
| `content` | The Page's HTML |
| `page.title` | The title as plain text (see `docs/page-metadata.md`) |
| `page.authors` | A list, each with `name` and `email` |
| `page.slug`, `page.description`, `page.keywords` | From the header (see `docs/page-metadata.md`) |
| `page.tags`, `page.tag_slugs` | The Tags' display names, in the order written, and their slugs (see `docs/page-metadata.md`, "Tags and Categories") |
| `page.category`, `page.category_slug` | The Category's display name and slug, or none |
| `page.draftdate`, `page.pubdate`, `page.revdate` | RFC 3339 text in the site's time zone, such as `2024-05-08T14:30:00-07:00` |
| `page.revnumber`, `page.revremark`, `page.draft`, `page.unlisted` | From the header |
| `page.collection` | The name of the Collection the Page is in, such as `blog`, or none |
| `page.attributes` | Every `page-*` attribute without the prefix: `:page-venue:` is `page.attributes.venue` |
| `page.source` | The Page's path in the Content Folder, such as `posts/tech/foo.adoc` |
| `page.url` | The Page's URL, root-relative and percent-encoded, such as `/posts/tech/foo/` |
| `page.word_count` | The Page's Word Count (see below) |
| `page.reading_minutes` | Minutes to read it at `words_per_minute` (250 by default), rounded up: at least 1 when the Page has any words |
| `site.title`, `site.url`, `site.author` | From `site.toml`. `site.url` and `site.author` are none when unset |
| `site.extra` | The `[extra]` table from `site.toml`: the Theme's own settings (below) |
| `site.build_date` | When the build started, as RFC 3339 text in the site's time zone, for a copyright year |
| `site.highlight_css` | The highlight stylesheet's URL, `/acdc-highlight.css`, or none |
| `docinfo.head`, `docinfo.header`, `docinfo.footer` | The Page's docinfo (below) |
| `layout` | The layout's name, such as `review`, for a `<body class>` |

#25 adds date objects, Listings and the rest of the Site Model.

Templates use `trim_blocks` and `lstrip_blocks`, as Pelican does. Missing values are chainable: an undefined value prints as nothing, and so does a key inside one, so `site.extra.twitter.card` works when the site has no `twitter` table. Calling a method on an undefined value is still an error. A value that's none, such as a missing `page.description`, prints as nothing too. To give it a fallback, use `|d("fallback", true)`, because `d` alone replaces only undefined values.

### Theme settings

A Theme reads its own settings from `site.extra`, which is the `[extra]` table in `site.toml`. Asguard itself doesn't read it. Values can be text, numbers, booleans, lists and tables. They're escaped like any other value, so a template uses `|safe` where it expects HTML, such as a colophon. A Profile's `[extra]` replaces the same top-level keys, so `[profiles.publish.extra]` can add feed links to published builds only.

```toml
[extra]
site_title = "Ann's site"
twitter = { card = true, username = "ann" }

[extra.links]
social = [{ label = "Mastodon", icon = "mastodon", url = "https://example.social/@ann" }]
```

### Filters

Besides MiniJinja's built-in filters, Asguard has a few generic ones. Anything only one Theme needs, such as star ratings, belongs in that Theme's macros.

| Filter | Does |
|---|---|
| `date(format)` | Formats a date with strftime specifiers: `{{ page.pubdate\|date("%a %-d %B, %Y") }}` gives `Wed 21 September, 2022`. It takes the RFC 3339 dates templates get, and any date a header can hold, such as a raw `page.attributes.gigdate`. The date is shown in the site's time zone. A missing date gives nothing, and text that isn't a date is an error |
| `ordinal` | The English suffix for a number: `{{ 21\|ordinal }}` gives `st`. Text that's a number works too, so `{{ page.pubdate\|date("%-d")\|ordinal }}` does |
| `absolute_url` | Puts the site's `url` in front of a root-relative URL, for Open Graph and other metadata: `{{ page.url\|absolute_url }}`. Without a site `url`, or for a URL with a scheme, the URL stays as it is |
| `escape`, `e` | Escapes `&`, `<`, `>`, `"` and `'`, as every value is escaped (below) |
| `tojson` | MiniJinja's: a value as JSON, safe inside `<script>`, for JSON-LD |

### Escaping

`.html.jinja`, `.html` and `.jinja` templates escape every value for HTML: `&`, `<`, `>`, `"` and `'`. Unlike MiniJinja's own escaping, `/` is left alone, so URLs in attributes stay readable. `content` and the docinfo parts aren't escaped, because they're HTML already. A title such as `Fish & Chips` is plain text, so it's written as `Fish &amp; Chips`. A template with its own type before `.jinja`, such as `feed.xml.jinja` or `robots.txt.jinja`, follows MiniJinja's rules: `.html` and `.xml` are escaped, and the rest isn't.

### Word Count

`page.word_count` counts the words a reader reads, after includes and conditionals. It counts the title and subtitle, section titles, captions, paragraphs (including table cells, admonitions and sidebars), list items, description lists, quotes and verses with their attribution and citation, and each footnote once. Inline monospace counts as part of its sentence. It leaves out listing, source, literal, passthrough, comment and STEM blocks, attribute entries, the author and revision lines, image alt text, raw passthroughs and concealed index terms. A word is a whitespace-separated token with a letter or digit, so a lone `—` or `&` isn't one.

Counting happens before every Page is known, so an xref with no text, such as `xref:other.adoc[]`, counts acdc's fallback text rather than the target's title that the Page shows.

Every Page has a Word Count, Drafts and Unlisted Pages included. `asguard index --json` gives it to scripts.

## Docinfo

Embedded HTML has no head, so acdc doesn't read docinfo for it. Asguard reads the files itself, with the names Asciidoctor uses, and the layout places them:

| `:docinfo:` value | Files |
|---|---|
| `shared` (the default) | `docinfo.html`, `docinfo-header.html` and `docinfo-footer.html` in the site's `docinfo/` folder |
| `private` | `<docname>-docinfo.html`, `<docname>-docinfo-header.html` and `<docname>-docinfo-footer.html` next to the Page. For `foo.adoc`, `<docname>` is `foo` |
| `shared-head`, `private-footer` and the like | One file each |
| `shared,private` | A comma-separated list combines them |
| unset (`:docinfo!:`) | None |

`:docinfo:` set with no value means `private`, as in Asciidoctor. Asciidoctor also reads private docinfo from `docinfodir`, but Asguard reads it from the Page's folder, so it stays with its Page. Private docinfo files are Partials, so they aren't published.

For each position, private content comes before shared content. Attribute references, such as `{site-title}`, are replaced with the values at the end of the Page's header, once for each `attributes` in `:docinfosubs:` (default `attributes`). Set `:docinfosubs:` to nothing to leave the text as it is. Values go in as written, so a `&` in an attribute is HTML, as in Asciidoctor. A file that doesn't exist is skipped. A docinfo file that's a symlink to a file outside the Site Directory is an error, and it isn't read.

## Source highlighting

With highlighting (the default build of Asguard), source blocks are highlighted with CSS classes (`highlight-css=class`). The build writes the colours to `output/acdc-highlight.css`, and layouts link to it with `site.highlight_css`. The stylesheet is made from the site's attributes: `source-highlighter`, `highlight-style` and the others in `site.toml` and the Profiles.

The class names differ between styles, so set `highlight-style` for the whole site in `site.toml`. A Page that sets another style gets a `highlight-style-mismatch` warning, because its source blocks would get the wrong colours. A Page can use `:highlight-css: inline` to have its own style. With `highlight-css = "inline"` in `site.toml`, or with highlighting turned off, no stylesheet is written, and `site.highlight_css` is none.
