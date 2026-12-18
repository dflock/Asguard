# parser: honor a caller-supplied `user-home`, and allow concealing `docdir` and `docfile` for file input

**Type:** Asciidoctor difference, plus a feature request · **Crate:** `acdc-parser`

## Summary

In `Unsafe` and `Safe` modes, `{user-home}`, `{docdir}` and `{docfile}` expand to absolute paths on the machine that runs the conversion. An application that publishes the output may not want to expose them.

1. **`user-home`:** Asciidoctor uses the caller's value if there is one. acdc silently ignores it.
2. **`docdir` and `docfile`:** for file input, acdc ignores the caller's values, as Asciidoctor does. An option to conceal them would still be useful.

Checked on `main` at `c09d018db` (2026-12-13).

## Example

```asciidoc
= Leak test

home={user-home} docdir={docdir} docfile={docfile}
```

`acdc convert -e -S <mode>`:

| Safe mode | Output |
|---|---|
| `unsafe`, `safe` | `home=/home/user docdir=/home/user/site docfile=/home/user/site/leak.adoc` |
| `server`, `secure` | `home=. docdir= docfile=leak.adoc` |

Asciidoctor gives the same results. With
`-a user-home=HOME -a docdir=guide -a docfile=guide/leak.adoc` in `unsafe` mode,
they differ:

| Processor | Output |
|---|---|
| acdc | `home=/home/user docdir=/home/user/site docfile=/home/user/site/leak.adoc` (unchanged, no warning) |
| Asciidoctor | `home=HOME docdir=/home/user/site docfile=/home/user/site/leak.adoc` |

Asciidoctor honors the caller's `user-home` in all four safe modes. I ran Asciidoctor.js 2.2.9 (Asciidoctor 2.0.23), and Asciidoctor 2.0.26 has the same rule in `document.rb`: `attr_overrides['user-home'] ||= USER_HOME`, or `'.'` from `Server` mode up.

In acdc, `initialize_safe_mode` (`acdc-parser/src/document_attribute.rs`) removes the caller's `user-home`. `with_attribute` and `with_defaults` values are both ignored.

## Why not use `Server` mode?

I'm building a static site generator, where pages include shared files such as `../shared/note.adoc`. `Server` mode conceals the paths, but also confines includes to the base directory:

- By default that's the page's own directory, so `../shared/note.adoc` is refused.
- With `with_base_dir(site_root)`, includes in the page itself resolve from the site root instead of the page's directory.

`Unsafe` mode with a custom `IncludeSourceProvider` resolves includes correctly, and the provider can enforce its own sandbox, but the paths are then visible to every document.

There is a partial workaround: read the file and pass it to `parse()` with `with_base_dir(page_dir)`. For string input, acdc keeps the caller's `docdir` and `docfile`. But warnings in the page no longer name its file, and `user-home` still can't be changed.

## Proposal

1. Keep a caller-supplied `user-home`, as Asciidoctor does.
2. Optionally, add a way to conceal `docdir` and `docfile` for file input, such as an `OptionsBuilder` setting that applies the `Server`-mode values to all three attributes in any safe mode. Asciidoctor has no equivalent.

The first would be enough to keep the home directory out of `{user-home}`. The second would cover the rest.
