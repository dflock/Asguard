# Diagnostics

Asguard reports every problem as a diagnostic on standard error: acdc's warnings and parse errors, include problems, `site.toml` errors and, later, Asguard's own checks. Warnings come from the parse result, not from logs.

## Severity and failure level

Each diagnostic is an `error`, a `warning` or `info`. The failure level decides when the exit status is non-zero:

| Level | Fails on |
|---|---|
| `error` (default) | any error |
| `warn` (or `warning`) | any warning or error |
| `none` | nothing |

Set it with `failure_level` in `site.toml`, or `--failure-level` on the command line, which wins. Output is written either way. A `site.toml` that can't be used always fails, because nothing can be built without it.

Includes that are missing, refused by the sandbox, or over a size limit are errors. Other acdc warnings keep acdc's severity. `--strict` (#16) will promote recovered content and undefined attributes to errors.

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
| `no-url` | A Page's `page_url` uses a `{<name>}` placeholder the Page doesn't set, or gives a URL with an empty, `.` or `..` part; the Page isn't written |
| `output-unwritable` | A file couldn't be written to the Output Folder |
| `static-copy` | A Static File couldn't be copied |
| Others | acdc's warning kinds, such as `missing-attribute`, `unresolved-reference` and `section-level-out-of-sequence` |
