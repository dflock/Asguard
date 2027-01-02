# Diagnostics

Asguard reports every problem as a diagnostic on standard error: acdc's warnings and parse errors, include problems, `site.toml` errors and Asguard's own checks. Warnings come from the parse result, not from logs.

## Severity and failure level

Each diagnostic is an `error`, a `warning` or `info`. The failure level decides when the exit status is non-zero:

| Level | Fails on |
|---|---|
| `error` (default) | any error |
| `warn` (or `warning`) | any warning or error |
| `none` | nothing |

Set it with `failure_level` in `site.toml`, or `--failure-level` on the command line, which wins. Output is written either way. A `site.toml` that can't be used always fails, because nothing can be built without it.

Includes that are missing, refused by the sandbox, or over a size limit are errors. Other acdc warnings keep acdc's severity.

### Strict mode

`--strict` on the command line, or `strict = true` in `site.toml` or a Profile, makes these errors:

- `missing-attribute`: a reference to an attribute that isn't defined where it's used. Defining it further down the Page is too late. An escaped reference, `\{name}`, is shown as written and isn't reported.
- `unknown-inline-macro`, below.
- `taxonomy-spelling`: a Tag or Category spelt differently from its most common spelling, so a published site can't show one Tag two ways (`docs/page-metadata.md`, "Tags and Categories").
- acdc's warnings for recovered content, where it had to guess: `content-recovery`, `conditional-error`, `unsupported-counter`, `unterminated-delimited-block`, `unterminated-table`, `table-unknown-format`, `table-incomplete-row`, `table-cell-overflow` and `table-column-count`.

Other warnings, such as `section-level-out-of-sequence`, stay warnings. A `publish` Profile with `strict = true` keeps everyday builds lenient and published ones strict.

## Checks and `asguard check`

Every build checks each Page's xrefs, images and local links against the Site Model. All of these are errors:

- **Xrefs** must name a Page, and after `#`, an ID it defines. A relative target is resolved from the file the xref is written in (`docs/urls.md`, "Links between Pages"). A local ID the Page doesn't define, such as `<<knuth84>>`, must be defined by exactly one other published Page. This check replaces acdc's `unresolved-reference` warning, which doesn't know about other Pages.
- **Images** are checked where the browser fetches them: the Page's `imagesdir` and the target, resolved against the Page's URL. So with `indexify`, `image::diagram.png[]` in `posts/foo.adoc` is fetched from `/posts/foo/diagram.png`, not from the folder the source is in. Something must be published there.
- **Inline SVGs** (`opts=inline`) are read by acdc, from the Page's folder. The file must exist, inside the Site Directory. A root-relative target such as `/images/x.svg` would be read from the filesystem's root, so it's an error too.
- **Local links**, `link:` targets and image `link=` targets, must reach a published Page or file, or a folder with a published `index.html`. On a Page, a `#fragment` must be one of its IDs. Links with a scheme, such as `https:` or `mailto:`, aren't checked.
- **Links to Drafts.** A published Page that links to a Draft that isn't published is an error, because the link is broken in that build. A Draft's own links to Drafts aren't errors.
- **Includes** that are missing, refused by the sandbox, or over a size limit, as above.
- **Unknown inline macros** are warnings: text like `pagelist:blog[]` that acdc left as text because it has no such macro. So is a block macro such as `image::x.png[]` inside a paragraph, often because a block title above it wrapped onto a second line. Monospace spans aren't searched, because that's where people write about syntax. To show one as text without the warning, write it as a passthrough: `+pagelist:blog[]+`.

`asguard check` runs the whole build, including rendering into layouts, so converter warnings and layout errors are found too, but it writes and copies nothing. It ends with a summary, such as `Checked 71 Pages: 3 errors, 20 warnings`, and its exit status follows the failure level, as `build`'s does.

## Human output

The default, `--log-format human`, shows each diagnostic with its file, line and column, a source snippet and any advice. A problem in an included file also shows each include line that led to it, innermost first. Paths inside the Site Directory are relative to it. Colour is used when standard error is a terminal and `NO_COLOR` isn't set.

## JSON output

`--log-format json` writes one JSON object per line, with the same keys every time:

```json
{"severity":"warning","code":"missing-attribute","message":"skipping reference to missing attribute: nope","file":"content/partials/b.adoc","line":3,"column":5,"advice":null,"included_from":[{"file":"content/page.adoc","line":6,"column":1}]}
```

| Key | Value |
|---|---|
| `severity` | `error`, `warning` or `info` |
| `code` | A stable kebab-case name for the kind of problem |
| `message` | What's wrong, without the location |
| `file`, `line`, `column` | Where, or `null`. Lines and columns start at 1, and columns count characters |
| `advice` | How to fix it, or `null` |
| `included_from` | Where `file` was included, innermost first, as `file`, `line` and `column`. Empty for a problem in the Page itself |

## Codes

| Code | Meaning |
|---|---|
| `site-config` | `site.toml` can't be read or has a mistake |
| `unknown-profile` | `--profile` names a Profile that doesn't exist |
| `include-refused` | The include sandbox refused an include |
| `include-not-found` | An included file doesn't exist |
| `include-unreadable` | An included file couldn't be read |
| `include-too-large` | An include, or all of a Page's includes, went over a size limit |
| `parse-error` | Any other parse failure |
| `content-unreadable` | Part of the Content Folder couldn't be read |
| `content-symlink` | A symlink in the Content Folder was skipped: it points outside the Site Directory or to a folder |
| `theme-unreadable` | Part of the Theme's `static/` folder couldn't be read |
| `theme-symlink` | A symlink in the Theme's `static/` folder was skipped: it points outside the Site Directory or to a folder |
| `unused-pattern` | An `ignore`, `static` or `partials` pattern, or a `static_urls` entry, matches nothing |
| `unknown-kind` | `asguard files --kind` names a kind that doesn't exist |
| `cli-attribute` | An `-a` value is malformed or names one of Asguard's own attributes |
| `folder-attribute-markup` | An `_attributes.adoc` value has a `<`, `>` or `&` that Pages will insert as HTML |
| `reserved-attribute` | `_attributes.adoc` sets one of Asguard's own attributes; the entry is ignored |
| `folder-attributes-content` | `_attributes.adoc` holds something other than attribute entries and comments; it's ignored |
| `folder-attributes-unreadable` | `_attributes.adoc` exists but couldn't be read |
| `folder-attributes-invalid` | The attributes in effect above an `_attributes.adoc` couldn't be used to parse it |
| `invalid-date` | A Page's date entry isn't a date Asguard can read |
| `date-order` | A Page's dates are out of order, such as drafted after it was published |
| `page-unreadable` | A Page couldn't be read |
| `site-unreadable` | The Site Directory couldn't be resolved, so a Page couldn't be parsed |
| `parser-options` | The parser or converter couldn't be configured with the attributes in effect |
| `render-error` | acdc couldn't convert a Page to HTML |
| `converter-warning` | A warning from converting a Page to HTML |
| `unknown-layout` | `:page-layout:` names a layout that doesn't exist; the Page gets `page` |
| `layout-error` | A layout template doesn't compile or fails; the Page isn't written. Reported once per problem, at the template's line |
| `layout-unreadable` | A template folder couldn't be searched |
| `duplicate-layout` | One template folder has more than one file for a layout, such as `review.html` and `review.html.jinja`; the first of `.html.jinja`, `.html` and `.jinja` is used |
| `docinfo-value` | `:docinfo:` has a value that isn't one of Asciidoctor's; it's ignored |
| `docinfo-subs` | `:docinfosubs:` names a substitution other than `attributes`; it's ignored |
| `docinfo-outside` | A docinfo file is a symlink to a file outside the Site Directory, so it isn't read |
| `docinfo-unreadable` | A docinfo file exists but couldn't be read |
| `highlight-css` | The highlight stylesheet couldn't be made |
| `highlight-style-mismatch` | A Page's `highlight-style` isn't the site's, so its source blocks get the wrong colours |
| `output-collision` | Two files would be written to one output path; only the first is written (`docs/urls.md`) |
| `no-url` | A Page's `page_url` or Collection `permalink` uses a `{<name>}` placeholder the Page doesn't set, or gives a URL with an empty, `.` or `..` part; the Page isn't written |
| `undated-page` | A Page's Collection `permalink` uses the date, and the Page has no `:page-pubdate:`, no date at the start of its file name, and, for a Draft, no `:page-draftdate:`; the Page isn't written (`docs/urls.md`) |
| `empty-slug` | A Tag or Category has no letters or digits, so it has no slug; it's ignored |
| `taxonomy-spelling` | A Page spells a Tag or Category differently from its most common spelling, which is what's shown (`docs/page-metadata.md`). An error with `--strict` |
| `category-outside-collection` | A Page outside a Collection sets `:page-category:`; it's ignored |
| `broken-xref` | An xref names a file that isn't a Page, a path outside the Content Folder, or an ID no Page defines |
| `ambiguous-xref` | A local ID the Page doesn't define is defined on more than one other Page |
| `broken-anchor` | An xref or link names a Page, but the Page has no such ID |
| `broken-image` | Nothing is published where an image is fetched from, or an `opts=inline` SVG doesn't exist |
| `image-outside-site` | An `opts=inline` SVG would be read from outside the Site Directory |
| `broken-link` | Nothing is published where a local link points |
| `unknown-inline-macro` | Text that looks like an inline macro acdc doesn't know, or a block macro inside a paragraph |
| `draft-link` | A published Page links to a Draft that isn't published |
| `output-unwritable` | A file couldn't be written to the Output Folder |
| `static-copy` | A Static File couldn't be copied |
| Others | acdc's warning kinds, such as `missing-attribute` and `section-level-out-of-sequence` |
