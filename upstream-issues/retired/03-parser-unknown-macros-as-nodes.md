# Proposal: optionally keep unknown block and inline macros as AST nodes

**Type:** feature proposal · **Crate:** `acdc-parser`

## Summary

Add an opt-in parser option that keeps macros acdc doesn't recognise, such as
`pagelist::posts[limit=5]` or `tag:widget[]`, as structured AST nodes with their
name, target, attributes and location, instead of turning them into paragraph
text. Converters would render these nodes exactly as today unless the
application handles them, so output is unchanged by default.

## Current behaviour

```asciidoc
pagelist::posts[limit=5]

Inline: tag:widget[] here.
```

```html
<div class="paragraph">
<p>pagelist::posts[limit=5]</p>
</div>
<div class="paragraph">
<p>Inline: tag:widget[] here.</p>
</div>
```

This matches Asciidoctor without registered extensions. But once the macro
has become paragraph text, the AST no longer records that there was a macro,
its target or its attributes. An application can only find it again by
pattern-matching text, which breaks on attribute values with quotes or
commas, and loses the macro's source location.

## Use case

Asciidoctor extensions register custom block and inline macros. Applications
built on acdc, such as a static site generator, need the same capability in a
Rust-native form. For example:

- `pagelist::posts[limit=5,sort=pubdate]` renders a list of recent posts
- `children::[]` lists the pages below the current one
- template-backed macros map `pricing::enterprise[currency=EUR]` to a template

The application also wants to *validate* macros: an unknown name or a missing
required attribute should be a located error, not text that silently ships.

## Proposal

```rust
let options = Options::builder()
    .with_preserve_unknown_macros(true) // or a set of macro names to preserve
    .build()?;
```

With the option on, the parser produces:

- `Block::Macro(BlockMacro { name, target, attributes, metadata, location })` for
  a line matching the block macro grammar (`name::target[attrlist]`) whose name
  isn't a built-in
- `InlineMacro::Custom { name, target, attributes, location }` for the inline
  form

`attributes` uses the same attribute-list parsing as built-in macros, including
positional and named attributes, quoting and attribute substitution, so
applications don't re-implement it.

Converters render these nodes as the literal source text they replace, so
output is identical to today. Applications render them through their own code,
for example through the render hooks proposed in a separate issue.

Allowing a set of names rather than a boolean would let applications preserve
only the macros they define. Unrelated text that happens to look like
`word::thing[]` would then be left alone.

## Questions

- Should the option take macro names (safer), a boolean, or both?
- Should a preserved macro whose name has no handler produce a warning from
  converters, or stay silent, as today?
