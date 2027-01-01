# URLs

Every Page and Static File has a URL, and is written to the file in the Output Folder that the URL names. URLs are root-relative, such as `/pages/stats.html`.

## Pages

A Page's URL comes from the `page_url` pattern in `site.toml`. The default is `/{folder}/{slug}`. A Page in a Collection uses the Collection's `permalink` instead (see "Collections" below).

The placeholders are:

| Placeholder | Value |
|---|---|
| `{slug}` | `:page-slug:`, or the file name without its extension |
| `{folder}` | The Page's folder in the Content Folder, such as `guide` for `guide/install.adoc`. Empty for a top-level Page, and the `//` this would leave becomes `/` |
| `{<name>}` | The Page's `:page-<name>:` attribute. A Page that doesn't set it has no URL: that's a `no-url` error, and the Page isn't written |

`{year}`, `{month}`, `{day}` and `{collection}` are for Collections' permalinks, so `page_url` can't use them. Placeholder names ignore case.

`url_style` decides how a URL ends when its pattern gives no ending:

| `url_style` | `guide/install.adoc` | Written to |
|---|---|---|
| `indexify` (default) | `/guide/install/` | `guide/install/index.html` |
| `html` | `/guide/install.html` | `guide/install.html` |
| `drop` | `/guide/install` | `guide/install.html`. The web server must serve it without the `.html` |

The diagrams show one toy site built in each style with the default `page_url`. `pages/site_stats.adoc` sets `:page-slug: stats`, and `images/logo.svg` is a Static File, which keeps its path in every style. `tools/diagrams/url_styles.py` draws them from real builds, so run it again after changing how URLs work.

![indexify: each Page is written to index.html in its own folder](images/url-style-indexify.svg)

![html: each Page is written to a .html file named after its slug](images/url-style-html.svg)

![drop: the same files as html, but the URLs have no .html](images/url-style-drop.svg)

A pattern that ends in `/`, or whose last part has an extension such as `.html`, keeps that ending in every style. A URL whose last part is `index` is its folder's URL in every style, so `guide/index.adoc` is `/guide/` and `index.adoc` is `/`.

## Collections

A Collection's Pages use its `permalink` (`docs/site-toml.md`, "Collections"). It can use every placeholder above, and these:

| Placeholder | Value |
|---|---|
| `{year}`, `{month}`, `{day}` | The Page's date, as four, two and two digits |
| `{collection}` | The Collection's name |

In a permalink, `{folder}` is the folder below the Collection's folder: `tech` for `posts/tech/foo.adoc` in a Collection whose folder is `posts`.

The date is `:page-pubdate:`. Without one, it's the date a file name starts with, as in `2024-05-08-my-post.adoc`, which is also the Page's pubdate, at midnight. Then the date isn't part of the default slug, so that Page's slug is `my-post`. A Draft with neither uses `:page-draftdate:`, so it has the URL it will have, though the date can change when it's published. A permalink that uses the date, for a Page with none of these, is an `undated-page` error, and the Page isn't written.

The URL's date is the date as written, in the offset it's written with: `:page-pubdate: 2024-01-04 00:32:59+00:00` is in `/2024/01/04/`, though it's the 3rd in `America/Vancouver`. That's what Pelican did. A date without an offset is in the site's `timezone`. Elsewhere, such as `page.pubdate` in templates, the date is in the site's `timezone`.

## Static Files

A Static File's URL is its path in the Content Folder, so `images/logo.svg` is `/images/logo.svg`. The `[static_urls]` table remaps files and folders:

```toml
[static_urls]
"extras/" = "/"                                    # extras/robots.txt is /robots.txt
"extras/keybase.txt" = "/.well-known/keybase.txt"  # but this one goes here
```

A key is a path in the Content Folder. A key ending in `/` is a folder, and its value must end in `/` too. When more than one key matches, the longest wins. A key that matches no Static File gets an `unused-pattern` warning.

A theme's Assets go in `theme/`, as `docs/layouts.md` describes.

## Encoding

URLs are percent-encoded, and output paths aren't. `files/My CV.pdf` is `/files/My%20CV.pdf`, written to `files/My CV.pdf`. Non-ASCII characters are encoded as UTF-8.

## Collisions

Two sources with one output file is an `output-collision` error that names both, and only the first is written. Published Pages come first, in path order, then Static Files. A Draft claims its URL only when Drafts are published. A theme Asset gives way to a Page or Static File without an error, so a site can replace an Asset.

## Links between Pages

Link to another Page with an xref to its source file. Asguard writes the target's URL, whatever `url_style` and `page_url` make it:

```asciidoc
See xref:../guide/install.adoc[the install guide] and xref:../guide/install.adoc#prereqs[].
```

- A relative target is resolved from the folder of the file the xref is written in. In a Partial, that's the Partial's folder, not the folder of the Page that includes it. So a Partial that Pages in different folders include links to the same place from all of them. Asciidoctor resolves it from the Page instead, because it pastes an include in as text.
- `other.adoc`, `other.adoc#id`, `other#id`, `other#` and `<<other.adoc>>` all name `other.adoc`.
- With no link text, the link gets the target's reftext, or else its title: the Page's title, or the title of the section or block that `#id` names.
- `<<knuth84>>`, an ID the Page doesn't define, links to the Page that does, if exactly one published Page does. A shared bibliography Page works like this.
- A Draft is a target only when Drafts are published.

A target that doesn't resolve is rendered as acdc renders it, such as `missing.html`, and the build reports it as an error (`docs/diagnostics.md`, "Checks and `asguard check`").

## Pelican's URLs

The author's site keeps Pelican's URLs with:

```toml
url_style = "html"   # with the default page_url: /pages/{slug}.html

[static_urls]
"extras/" = "/"
"extras/keybase.txt" = "/.well-known/keybase.txt"

[collections.blog]   # Pelican's ARTICLE_PATHS and ARTICLE_URL
folder = "posts"
permalink = "/blog/{year}/{month}/{day}/{slug}/"
```

The permalink ends in `/`, so posts are `index.html` files in their own folders, whatever `url_style` is.
