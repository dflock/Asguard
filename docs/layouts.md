# Layouts and `asguard build`

`asguard build` renders every Page and writes it into the Output Folder (`output` in `site.toml`, default `output/`). acdc converts the Page to HTML in embedded mode, with no `<html>`, `<head>` or title. The Page's layout, a MiniJinja template, then wraps that HTML. The build also copies the Static Files into the Output Folder.

Until URLs are computed (#13), each file keeps its Content Folder path. `posts/tech/foo.adoc` is written to `output/posts/tech/foo.html`, and `images/logo.svg` is copied to `output/images/logo.svg`. If two files would be written to one path, such as `pages/cv.adoc` and `pages/cv.html`, that's an `output-collision` error, and only the Page is written. A Static File is copied again only when its size or modification time has changed. The copy gets the source's modification time. Asguard never deletes anything in the Output Folder.

Pages render in parallel. The diagnostics come out in path order, so two builds of the same site report the same thing.

## Choosing a layout

A Page names its layout with `:page-layout:`, for example `:page-layout: review`. Without one, it gets the `page` layout. Layout `review` is the template `review.html` or, if there's none, `review.html.j2`. That way a Pelican theme's file names work as they are.

Asguard looks for templates in these folders, in order, and the first folder with either file wins:

1. The site's `templates/` folder, in the Site Directory.
2. The Theme's `templates/` folder, when `site.toml` sets `theme`.

`extends`, `include` and `import` find templates in the same order. So a site can replace one of its Theme's templates, such as `base.html.j2`, without copying the rest.

When neither folder has a `page` layout, Asguard uses a minimal one of its own. It gives a valid HTML page with the title, description, highlight stylesheet, docinfo and content. A `:page-layout:` that names no template is an `unknown-layout` error, and the Page gets `page` instead. A template that doesn't compile or that fails is a `layout-error`, located at the template's line. The Page isn't written, and the error is reported once, however many Pages use the template.

## Template variables

| Variable | Contents |
|---|---|
| `content` | The Page's HTML |
| `page.title` | The title as plain text (see `docs/page-metadata.md`) |
| `page.authors` | A list, each with `name` and `email` |
| `page.slug`, `page.description`, `page.keywords`, `page.tags` | From the header (see `docs/page-metadata.md`) |
| `page.draftdate`, `page.pubdate`, `page.revdate` | RFC 3339 text in the site's time zone, such as `2024-05-08T14:30:00-07:00` |
| `page.revnumber`, `page.revremark`, `page.draft`, `page.unlisted` | From the header |
| `page.attributes` | Every `page-*` attribute without the prefix: `:page-venue:` is `page.attributes.venue` |
| `page.source` | The Page's path in the Content Folder, such as `posts/tech/foo.adoc` |
| `page.url` | The Page's URL, root-relative, such as `/posts/tech/foo.html` |
| `site.title`, `site.url` | From `site.toml`. `site.url` is none without `url` |
| `site.highlight_css` | The highlight stylesheet's URL, `/acdc-highlight.css`, or none |
| `docinfo.head`, `docinfo.header`, `docinfo.footer` | The Page's docinfo (below) |
| `layout` | The layout's name, such as `review`, for a `<body class>` |

#25 adds date objects, Listings and the rest of the Site Model.

Templates use `trim_blocks` and `lstrip_blocks`, as Pelican does. Missing values are lenient, as in Jinja2: an undefined value prints as nothing. A value that's none, such as a missing `page.description`, prints as nothing too.

### Escaping

`.html` and `.html.j2` templates escape every value for HTML: `&`, `<`, `>`, `"` and `'`. `content` and the docinfo parts aren't escaped, because they're HTML already. A title such as `Fish & Chips` is plain text, so it's written as `Fish &amp; Chips`. Other file types, such as `.txt` or `.xml.j2`, follow MiniJinja's rules: `.xml` is escaped, and the rest isn't.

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
