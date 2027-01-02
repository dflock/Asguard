# Page metadata

A Page's metadata is its AsciiDoc header: the `= Title` line, the author line, the revision line and the attribute entries after them. There is no front matter. The header ends at the first blank line, so attribute entries after it belong to the body and aren't metadata.

| Metadata | From |
|---|---|
| Title | `= Title`, as plain text. acdc splits a title at its last `: ` into title and subtitle; Asguard joins them back. |
| Authors | The author line or `:author:`, or else `author` in `site.toml` |
| Slug | `:page-slug:`, or the file name without `.adoc`. In a Collection, a date at the start of the file name, as in `2024-05-08-my-post.adoc`, isn't part of it |
| Description | `:description:` |
| Keywords | `:keywords:`, split at commas |
| Tags | `:page-tags:`, split on `;` if it has one, or else on `,`, as Pelican does. Or else the keywords. See "Tags and Categories" below |
| Category | Only for a Page in a Collection: `:page-category:`, or else the first folder below the Collection's folder. See "Tags and Categories" below |
| Drafted | `:page-draftdate:` |
| Published | `:page-pubdate:`. In a Collection, the date a file name starts with, at midnight, is the default |
| Last revised | `:revdate:`, or the date in the revision line |
| Version and note | `revnumber` and `revremark`, from the revision line or their entries |
| Draft, Unlisted | `:page-draft:`, `:page-unlisted:` |
| Page attributes | Every `page-*` attribute, which templates see without the prefix: `:page-layout: review` is `layout` |
| Collection | Not from the header: the name of the Collection whose folder the Page is in, if any (`docs/site-toml.md`) |

## Tags and Categories

Tags and Categories are Taxonomies. Each value is identified by its slug, so `Rust` and `rust` are one Tag:

- **Slugs:** character references in the value are decoded first, so `&amp;` is `&`. Then the value is transliterated and lowercased, and every run of other characters becomes one `-`: `Sigur Rós` is `sigur-ros`, `home & garden` is `home-garden` and `Node.js` is `node-js`. That gives Pelican's slug for every Tag and Category on the author's site. A value with no letters or digits, such as `!!!`, has no slug: it gets an `empty-slug` warning and is ignored.
- **Display names:** a value is shown by its most common spelling, counted over every Page, Drafts included. A tie goes to the spelling first used in path order. A Page that spells it differently gets a `taxonomy-spelling` warning, an error with `--strict`, and templates show the common spelling there too.
- **One each:** a Tag written twice on one Page, by slug, is kept once.
- **Categories:** a Page in a Collection gets its Category from `:page-category:`, or else from the first folder below the Collection's folder: `posts/tech/til/foo.adoc` in a Collection whose folder is `posts` is in `tech`. A Page directly in the Collection's folder has none. On a Page outside a Collection, `:page-category:` gets a `category-outside-collection` warning and is ignored.

Any Page can have Tags. Listings (#22) decide which Pages a Tag's page lists.

## Dates

Dates can be written as:

- `2024-05-08`, meaning midnight;
- `2024-05-08 14:30` or `2024-05-08 14:30:00`, with `T` instead of the space if you like, and optional fractions of a second;
- either of those with an offset: `Z`, `-07:00`, `-0700` or `-07`, with or without a space before it.

Month, day and hour can have one digit. A date without an offset is in the site's `timezone`. Every date is converted to the site's time zone. A Collection's dated URL is the exception: it keeps the day as written, in the offset it's written with (`docs/urls.md`).

A date Asguard can't read is an error at its entry. A Page drafted after it was published, or published after it was last revised, gets a `date-order` warning.
