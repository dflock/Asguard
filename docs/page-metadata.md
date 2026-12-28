# Page metadata

A Page's metadata is its AsciiDoc header: the `= Title` line, the author line, the revision line and the attribute entries after them. There is no front matter. The header ends at the first blank line, so attribute entries after it belong to the body and aren't metadata.

| Metadata | From |
|---|---|
| Title | `= Title`, as plain text. acdc splits a title at its last `: ` into title and subtitle; Asguard joins them back. |
| Authors | The author line or `:author:`, or else `author` in `site.toml` |
| Slug | `:page-slug:`, or the file name without `.adoc` |
| Description | `:description:` |
| Keywords | `:keywords:`, split at commas |
| Tags | `:page-tags:`, split at commas, or else the keywords |
| Drafted | `:page-draftdate:` |
| Published | `:page-pubdate:` |
| Last revised | `:revdate:`, or the date in the revision line |
| Version and note | `revnumber` and `revremark`, from the revision line or their entries |
| Draft, Unlisted | `:page-draft:`, `:page-unlisted:` |
| Page attributes | Every `page-*` attribute, which templates see without the prefix: `:page-layout: review` is `layout` |

## Dates

Dates can be written as:

- `2024-05-08`, meaning midnight;
- `2024-05-08 14:30` or `2024-05-08 14:30:00`, with `T` instead of the space if you like, and optional fractions of a second;
- either of those with an offset: `Z`, `-07:00`, `-0700` or `-07`, with or without a space before it.

Month, day and hour can have one digit. A date without an offset is in the site's `timezone`. Every date is converted to the site's time zone, so the day in a dated URL is the day there.

A date Asguard can't read is an error at its entry. A Page drafted after it was published, or published after it was last revised, gets a `date-order` warning.
