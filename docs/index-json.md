# `asguard index`

`asguard index` lists every Page as Indexing found it, Drafts included. It parses the site but runs no checks, renders nothing and writes nothing. It takes the same `--profile`, `-a` and `--failure-level` options as `asguard build`.

Without options it prints one tab-separated line per Page, in Content Folder path order:

```
pages/404.adoc	/pages/404/	-	unlisted	Not Found
posts/first.adoc	/posts/first/	2020-04-28	-	First Post: A Subtitle
posts/later.adoc	/posts/later/	2021-06-16	draft	Later
```

The columns are the source, the URL, the date (`page-pubdate`, else `page-draftdate`, else `-`), the flags (`draft`, `unlisted`, or `-`) and the title.

## `--json`

`asguard index --json` writes the Site Model as JSON on standard output, for scripts such as stats plots:

```sh
asguard index --json > index.json
```

Diagnostics go to standard error, as for `asguard build`. The JSON is written even when Indexing reports problems, and the exit status follows `failure_level`: pass `--failure-level none` if a script shouldn't stop on a broken Page.

```json
{
  "schema": 1,
  "generator": "asguard 0.1.0",
  "site": { "url": "https://example.test/", "title": "S" },
  "pages": [
    {
      "source": "posts/first.adoc",
      "url": "/posts/first/",
      "title": "First Post: A Subtitle",
      "slug": "first",
      "description": "The first one.",
      "authors": ["Ada Lovelace"],
      "pubdate": "2020-04-28T09:30:00-07:00",
      "draftdate": null,
      "revdate": null,
      "draft": false,
      "unlisted": false,
      "published": true,
      "tags": ["rust", "web"],
      "tag_slugs": ["rust", "web"],
      "category": null,
      "category_slug": null,
      "keywords": ["rust", "web"],
      "attributes": { "pubdate": "2020-04-28 09:30", "relative-src-path": "posts/first.adoc", "series": "intro" },
      "collection": null,
      "word_count": 5,
      "reading_minutes": 1
    }
  ]
}
```

The output is pretty-printed with two-space indents.

### Top level

| Field | Type | Meaning |
|---|---|---|
| `schema` | integer | The schema version, currently `1` |
| `generator` | string | `asguard` and its version |
| `site.url` | string or `null` | The site URL from `site.toml` or the Profile, ending in `/` |
| `site.title` | string | The site title |
| `pages` | array | Every Page, Drafts included, in Content Folder path order |

### Each Page

| Field | Type | Meaning |
|---|---|---|
| `source` | string | Its path in the Content Folder, with `/` separators |
| `url` | string | Its root-relative, percent-encoded URL ([URLs](urls.md)) |
| `title` | string or `null` | The title as plain text, with any subtitle after `: ` |
| `slug` | string | `:page-slug:`, or the file name without its extension |
| `description` | string or `null` | `:description:` |
| `authors` | array of strings | The authors' names. Email addresses are left out, so the file is safe to commit or publish |
| `pubdate` | string or `null` | `:page-pubdate:`, RFC 3339 in the site time zone |
| `draftdate` | string or `null` | `:page-draftdate:`, the same way |
| `revdate` | string or `null` | `revdate`, the same way |
| `draft` | boolean | `:page-draft:` is set |
| `unlisted` | boolean | `:page-unlisted:` is set |
| `published` | boolean | This build publishes the Page: `false` for a Draft unless `publish_drafts` is on, as with `--profile draft` |
| `tags` | array of strings | The Tags as written: `:page-tags:` split on `;` or `,`, or else the keywords, one of each by slug ([Page metadata](page-metadata.md#tags-and-categories)) |
| `tag_slugs` | array of strings | The slug of each Tag, in the same order as `tags` |
| `category` | string or `null` | The Category's display name: its most common spelling |
| `category_slug` | string or `null` | The Category's slug |
| `keywords` | array of strings | `:keywords:`, split at commas |
| `attributes` | object of strings | Every `page-*` attribute, without the prefix ([Page metadata](page-metadata.md)) |
| `collection` | string or `null` | The name of the Collection the Page is in ([`site.toml`](site-toml.md#collections)) |
| `word_count` | integer | The Page's Word Count ([Word Count](layouts.md#word-count)) |
| `reading_minutes` | integer | Minutes to read it at `words_per_minute`, rounded up: at least 1 when the Page has any words |

There's no single `date`: a script that wants one uses `pubdate`, or else `draftdate`. Static Files aren't listed.

### Versioning

- Adding a field keeps `schema`. Scripts should ignore fields they don't know.
- Removing or renaming a field, or changing its type or meaning, bumps `schema`.

Templates see the Tags by their display names, the most common spelling. `tags` here is as each Page writes them.
