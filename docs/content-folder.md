# The Content Folder

Asguard walks the Content Folder (`content` in `site.toml`) and decides what each file is. The first rule that matches wins:

1. **Ignored**, and not part of the site: a file or folder that matches an `ignore` pattern, or whose name ends with `~`. Outside Static folders, names starting with `.` are ignored too, such as `.git/` and `.DS_Store`.
2. **Static File**, published as it is: anything in a Static folder. That's `static/` at the top of the Content Folder, and whatever the `static` patterns match. Inside a Static folder, hidden files such as `.htaccess` are published, and `.adoc` files aren't Pages.
3. **Partial**: a Page's private docinfo, `<docname>-docinfo.html`, `<docname>-docinfo-header.html` or `<docname>-docinfo-footer.html` (see `docs/layouts.md`). Its Page reads it, and it isn't published.
4. **Site File**, which configures the site: `_attributes.adoc` (see `docs/attributes.md`) and `nav.adoc`.
5. **Partial**, for including only: an AsciiDoc file whose name starts with `_`, or that's in a folder whose name does, or that's in a Partial folder. Partial folders are any folder named `partials`, and whatever the `partials` patterns match.
6. **Page**: any other AsciiDoc file (`.adoc` or `.asciidoc`).
7. **Static File**: any other file, such as `pages/cv.html`.

Files are listed in path order, so builds don't depend on the order the file system returns them.

`asguard files` lists every file and its kind. `--kind page,partial` shows only some kinds, and `--ignored` adds what was ignored.

`asguard index` lists every Page with its URL, date, flags and title, and `asguard index --json` writes them as JSON for scripts ([`asguard index`](index-json.md)).

## Patterns

`ignore`, `static` and `partials` take patterns, matched like `.gitignore` lines against paths from the Content Folder:

| Pattern | Matches |
|---|---|
| `stats` | A file or folder named `stats`, at any depth. A pattern without `/` matches names. |
| `*.py` | Any `.py` file, at any depth |
| `pages/old/*` | Everything in `pages/old/`. A pattern with `/` matches the whole path; a leading `/` changes nothing. |
| `build/` | Folders named `build`, not files. A trailing `/` matches folders only. |
| `docs/**/draft-*.adoc` | `**` matches any number of folders; `*` and `?` don't match `/` |

A pattern that matches a folder matches everything in it. A pattern that matches nothing gets an `unused-pattern` warning, which catches typos. A pattern can't contain `..`.

## Symlinks

A symlink to a file inside the Site Directory is treated like the file. A symlink to a file outside it is skipped with a warning, so builds don't depend on what's outside the site. A symlink to a folder isn't followed.
