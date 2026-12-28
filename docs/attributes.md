# Attributes

A Page's AsciiDoc attributes come in layers. A later layer wins over an earlier one:

1. `[attributes]` in `site.toml`.
2. `_attributes.adoc` in the Content Folder, then in each folder below it down to the Page's own folder.
3. Soft-set `-a name=value@` on the command line.
4. The Page's header.
5. Profile attributes, then `-a` on the command line, then Asguard's own attributes.

A Page's header can override layers 1 to 3. Layer 5 is locked, so the header can't change it. Use layer 5 for values a build must decide, such as `draft` in the `draft` Profile.

An attribute reference such as `{product}` gives a site-wide variable. Keep external URLs in one place with a `url-*` convention: write `:url-acdc: https://github.com/nlopes/acdc` once in `content/_attributes.adoc`, then `{url-acdc}[acdc]` in any Page.

## `_attributes.adoc`

A file of attribute entries that applies to every Page in its folder and the folders below it.

```asciidoc
// content/docs/_attributes.adoc
:product: Asguard
:url-acdc: https://github.com/nlopes/acdc
:icons: font
:sectanchors!:
```

- Asguard parses each file once, with the layers above it already applied. So a value can refer to them, as in `:docs-title: {site-title} docs`.
- Blank lines and comments between entries are fine. Any other content, such as a paragraph or a `= Title`, gets a `folder-attributes-content` warning and is ignored.
- An entry for one of Asguard's own attributes, such as `page-url`, gets a `reserved-attribute` warning and is ignored.
- Includes work as they do in Pages, inside the include sandbox.
- Values go into Pages as written, as `site.toml` and `-a` values do. That's right for URLs and for `pass:[…]`. In prose, though, a `<`, `>` or `&` goes in as HTML, where the same entry in a Page's header would be escaped. Such a value gets a `folder-attribute-markup` warning, unless it's a URL or the `&` starts a character reference such as `&amp;`. Write `&lt;`, `&gt;` and `&amp;` to show the characters.

`_attributes.adoc` is a Site File, so it isn't published.

## Command line

`-a`, or `--attribute`, takes Asciidoctor's forms, and can be repeated:

| Form | Effect |
|---|---|
| `-a name=value` | Set and lock |
| `-a name` | Set with an empty value, and lock |
| `-a name!` or `-a '!name'` | Unset and lock |
| `-a name=value@` or `-a name@` | Soft set, which a header can override |

A later `-a` for the same name replaces an earlier one. Asguard's own attributes can't be set this way. `asguard config` prints the CLI attributes under `locked_attributes` and `soft_attributes`.

## Asguard's own attributes

Every Page gets these, and nothing can override them:

- `env=site`, `env-site`, `site-gen=asguard`, `site-gen-asguard`, `experimental`, `site-title`, `site-url`, `data-uri!` and `docinfodir=docinfo` (see `docs/site-toml.md`).
- `page-relative-src-path`: the Page's path in the Content Folder, with `/` separators, such as `posts/tech/debugging-cron-jobs.adoc`.

`page-url`, `page-edit-url`, `page-origin-url` and `page-origin-refname` are reserved, and will be set once URLs exist.
