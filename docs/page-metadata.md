# Page metadata

A Page's metadata is its AsciiDoc header: the `= Title` line, the author line, the revision line and the attribute entries after them. There is no front matter. The header ends at the first blank line, so attribute entries after it belong to the body and aren't metadata.

| Metadata | From |
|---|---|
| Title | `= Title`, as plain text. acdc splits a title at its last `: ` into title and subtitle; Asguard joins them back. |
| Authors | The author line or `:author:`, or else `author` in `site.toml` |
| Slug | `:page-slug:`, or the file name without `.adoc`. In a Collection, a date at the start of the file name, as in `2024-05-08-my-post.adoc`, isn't part of it |
| Description | `:description:` |
| Keywords | `:keywords:`, split at commas |
| Tags | `:page-tags:`, split at commas, or else the keywords |
| Drafted | `:page-draftdate:` |
| Published | `:page-pubdate:`. In a Collection, the date a file name starts with, at midnight, is the default |
| Last revised | `:revdate:`, or the date in the revision line |
| Version and note | `revnumber` and `revremark`, from the revision line or their entries |
| Draft, Unlisted | `:page-draft:`, `:page-unlisted:` |
| Page attributes | Every `page-*` attribute, which templates see without the prefix: `:page-layout: review` is `layout` |
| Collection | Not from the header: the name of the Collection whose folder the Page is in, if any (`docs/site-toml.md`) |

## Dates

Dates can be written as:

- `2024-05-08`, meaning midnight;
- `2024-05-08 14:30` or `2024-05-08 14:30:00`, with `T` instead of the space if you like, and optional fractions of a second;
- either of those with an offset: `Z`, `-07:00`, `-0700` or `-07`, with or without a space before it.

Month, day and hour can have one digit. A date without an offset is in the site's `timezone`. Every date is converted to the site's time zone. A Collection's dated URL is the exception: it keeps the day as written, in the offset it's written with (`docs/urls.md`).

A date Asguard can't read is an error at its entry. A Page drafted after it was published, or published after it was last revised, gets a `date-order` warning.
