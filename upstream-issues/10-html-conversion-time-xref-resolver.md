# html: conversion-time resolver for cross-references to other pages (tracking #504 follow-up)

**Type:** feature request (tracking) · **Crate:** `acdc-converters-html`, possibly `acdc-parser`

## Summary

This is a public tracking issue for the resolver you planned on #504, so it has
somewhere to live outside the closed PR:

> I am planning a resolver that runs during conversion, after you parse all
> pages. The converter calls it for each xref to another document, and for each
> ID that the specific "being parsed" page doesn't define. Your resolver can use
> your site index to return the URL and the link text. I can do all this after
> merging the PRs above without a breaking change so will do that then.

No need to reply if it's already on your list. Feel free to close this if you'd
rather track it privately.

## What it would fix

`index.adoc`, converted with `-a relfileprefix=/ -a relfilesuffix=/`:

```asciidoc
= Home

See xref:guide/install.adoc#prereqs[].

As shown in <<knuth84>>.
```

On `main` at `c09d018db`:

```html
<p>See <a href="/guide/install/#prereqs">/guide/install/</a>.</p>
<p>As shown in <a href="#knuth84">[knuth84]</a>.</p>
```

with `invalid reference: knuth84`. A static site generator that knows every page
would render:

```html
<p>See <a href="/guide/install/#prereqs">Prerequisites</a>.</p>
<p>As shown in <a href="/references/#knuth84">[Knuth84]</a>.</p>
```

Reference normalizers (#554) can't do this. They run while one page is parsed,
so they don't know whether the page defines `knuth84` later, and they can't return
link text.

## Shape that would work for me

- **Called for:** each xref to another document, and each local ID the page
  doesn't define, as you described.
- **Receives:** the target as parsed (path and fragment), and the xref's
  `SourceLocation`, so the application can report errors at the right line.
- **Returns:** an optional URL and optional link text. `None` keeps today's
  output. Explicit link text in the source (`xref:a.adoc#b[Text]`) should
  still win.
- **Link text:** plain text that acdc escapes, like `InlineMacroOutput::Text`.

One related question: the parser reports `invalid reference` before the resolver
can run. Filtering `WarningKind::UnresolvedReference` for the IDs the resolver
handles works for me. If you'd prefer the converter to handle that, that works too.
