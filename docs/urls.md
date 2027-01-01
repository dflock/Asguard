# URLs

Every Page and Static File has a URL, and is written to the file in the Output Folder that the URL names. URLs are root-relative, such as `/pages/stats.html`.

## Pages

A Page's URL comes from the `page_url` pattern in `site.toml`. The default is `/{folder}/{slug}`. Collections (#19) will give their Pages their own patterns.

The placeholders are:

| Placeholder | Value |
|---|---|
| `{slug}` | `:page-slug:`, or the file name without its extension |
| `{folder}` | The Page's folder in the Content Folder, such as `guide` for `guide/install.adoc`. Empty for a top-level Page, and the `//` this would leave becomes `/` |
| `{<name>}` | The Page's `:page-<name>:` attribute. A Page that doesn't set it has no URL: that's a `no-url` error, and the Page isn't written |

`{year}`, `{month}`, `{day}` and `{collection}` are for Collections' permalinks, so `page_url` can't use them.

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

## Pelican's URLs

The author's site keeps Pelican's URLs with:

```toml
url_style = "html"   # with the default page_url: /pages/{slug}.html

[static_urls]
"extras/" = "/"
"extras/keybase.txt" = "/.well-known/keybase.txt"
```

Its posts' `/blog/{year}/{month}/{day}/{slug}/` comes with Collections (#19).
