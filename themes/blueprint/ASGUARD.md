# Using blueprint with Asguard

These templates were ported from Pelican for Asguard (#10). The Pelican files that are still here (`README.md`, `pyproject.toml` and `poetry.lock`) aren't used by Asguard.

## `site.toml`

```toml
theme = "themes/blueprint"
html_variant = "semantic"   # the CSS was written for Asciidoctor's html5s

[attributes]
highlight-style = "one-dark-pro"
```

The theme links Asguard's highlight stylesheet (`site.highlight_css`), so source blocks get the colours of the site's `highlight-style`. `static/css/giallo-one-dark-pro.css` is from an older giallo, whose class names acdc no longer writes. It's still copied, but the theme doesn't link it.

## Settings in `[extra]`

Every setting is optional. When one is missing, the part of the page that needs it is left out.

| Key | Used for |
|---|---|
| `site_title` | The site name in JSON-LD, Open Graph and the Twitter card. Falls back to `title` |
| `description` | The site description: the home page's meta description and the Person JSON-LD |
| `domain` | The domain in the Twitter card and Dublin Core |
| `copyright_from` | The first year in the footer's copyright line |
| `email` | A mailto link in the footer |
| `author_email` | The author's email in a post's JSON-LD, when the header gives none |
| `page_schema` | The schema.org type of every Page, such as `article`. A Page's `:page-schema:` wins. Default `WebPage` |
| `open_graph`, `dublin_core` | Write the Open Graph or Dublin Core metadata |
| `theme_switcher` | Show the light/dark theme toggle |
| `categories_on_menu`, `pages_on_menu` | Show Categories or Pages in the header (they come with #21 and #22) |
| `index_templates` | A table from Category name to index item template: `{ til = "minimal" }` uses `index_item_minimal.html.jinja` |
| `pdf` | Link a PDF version of each Page |
| `colophon.title`, `colophon.content` | The footer's colophon. `content` is HTML |
| `links.header` | Links in the header, after the Categories |
| `links.site`, `links.social`, `links.other` | The three link lists in the footer |
| `feeds.atom`, `feeds.rss` | Feed URLs, relative to the site, for the footer and `<link rel="alternate">` |
| `twitter.username`, `twitter.account_id`, `twitter.card`, `twitter.tweet_button` | The Twitter card and Tweet button |
| `facebook_app_id` | Open Graph's `fb:app_id` |
| `google_analytics.id`, `google_analytics.universal`, `google_analytics.v` | Google Analytics |
| `disqus_sitename` | Disqus comments |

Each link is a table with `label`, `url` and an optional `icon`. The icon is the name of a symbol in `static/images/icon_sheet.svg`.

```toml
[extra.links]
site = [{ label = "Home", icon = "home", url = "/" }]
social = [{ label = "Mastodon", icon = "mastodon", url = "https://cosocial.ca/@duncanlock" }]
header = [{ label = "til", icon = "tag", url = "/tag/til.html" }]

# Feeds only in published builds.
[profiles.publish.extra]
feeds = { atom = "feeds/all.atom.xml", rss = "feeds/all.rss.xml" }
```

## Page attributes

| Attribute | Used for |
|---|---|
| `:page-layout:` | `article` for posts, `review` for gig reviews, `page` (the default) for the rest |
| `:page-thumbnail:` | The Open Graph and Twitter image |
| `:page-extra_css:` | CSS for this Page only, in a `<style>` element |
| `:page-schema:` | This Page's schema.org type |
| `:page-artist:`, `:page-venue:`, `:page-rating:`, `:page-gigdate:` | A review's sidebar. The rating is out of 5 |

## Not ported yet

These parts of the templates wait for data Asguard doesn't have yet. They render as nothing until then.

- Categories in the header and the sidebar (#21).
- Related posts and series (#31). The theme draws Series from `site.pages`.
- Word count and reading time (#18).
- The table of contents in the sidebar (#25). Until then acdc places it at the top of the content, as `:toc:` asks.
- The Listing templates: index, archives, tags, categories, author and drafts (#21, #22).

The footer still says "Powered by Pelican".
