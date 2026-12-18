# html: image reads for `data-uri` and inline SVG can't be seen or confined by the application

**Type:** feature request / hardening · **Crate:** `acdc-converters-html`

## Summary

The HTML converter reads local image files in three cases: `:data-uri:`, SVG
images with `opts=inline`, and image icons (admonitions and `icon:`) with
`:data-uri:`. These reads go straight to the file system (`read_image` in
`converters/html/src/image_assets.rs`), not through the parser's
`IncludeLoader`.

An application that controls includes with a custom `IncludeSourceProvider`
therefore can't see these reads or limit them. In `Unsafe` mode, a document can
embed any readable file. This matches Asciidoctor, so I'm not reporting it as a
bug, but it's the one gap left for applications that handle file access
themselves.

Checked on `main` at `c09d018db` (2026-12-13).

## Example

`outside.txt` and `outside.svg` sit next to a `site/` folder, and
`site/t.adoc` is:

```asciidoc
= T
:data-uri:

image::../outside.txt[x]

image::../outside.svg[y,opts=inline]

image::/etc/hostname[a]
```

`acdc convert -e -S unsafe`:

| Target | Output |
|---|---|
| `../outside.txt` | `<img src="data:image/txt;base64,...">`, containing the text file |
| `../outside.svg`, `opts=inline` | the SVG markup, inlined into the page |
| `/etc/hostname` | `<img src="data:application/octet-stream;base64,...">`, containing the file |

Asciidoctor gives the same output in `Unsafe` mode. Its MIME type also comes from
the extension alone (`image/#{ext}`), so `image/txt` matches it too.

In `Safe` and `Server` modes, acdc refuses all three with a warning. It resolves
symlinks before checking, which Asciidoctor doesn't, so a symlink inside the
folder can't escape it.

## Why `Safe` mode doesn't solve it

`Safe` mode confines image reads to `RenderOptions::source_dir`, which is also
the directory relative targets resolve from. For a site with shared images,
neither choice works:

- With the page's directory, `image::../images/logo.svg[opts=inline]` is
  refused.
- With the site root, relative targets in the page resolve from the site root
  instead of the page's directory.

Asciidoctor has the same trade-off with its `base_dir`. But in acdc, custom
stylesheets are already confined to the parser's `base_dir` rather than
`source_dir` (#576), so image reads are the odd ones out.

## Why it matters

- A caller can block `data-uri` by locking `data-uri!` as a caller attribute,
  which works today. Nothing in `Unsafe` mode blocks `opts=inline`.
- The application doesn't see these reads, so it can't record that a page
  depends on an image, and an incremental build won't rebuild the page when the
  image changes.

## Proposal

Any of these would help, roughly in order of preference:

1. **Read local images through a caller-supplied provider,** like
   `IncludeSourceProvider`, after acdc has resolved the path and applied its
   safe-mode checks. This would go with the asset URL resolver discussed on
   #504: that one decides the URL, and this one supplies the bytes.
2. **Separate the confinement root from the resolution directory,** for example
   with a `RenderOptions` field. Then `Safe` mode could confine images to a site
   root while relative targets still resolve from the page. Using the parser's
   `base_dir` as the root, as stylesheets do, would be a start.
3. **Document** in the safe-mode section that these reads don't go through the
   include loader, and that `Unsafe` mode doesn't confine them.
