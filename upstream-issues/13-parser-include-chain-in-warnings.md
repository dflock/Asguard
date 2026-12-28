# parser: include chains for all warnings, with the include lines

**Type:** bug and feature request · **Crate:** `acdc-parser` · **Repository:** nlopes/acdc

Checked at `bccfd58ff`. `page.adoc` includes `partials/a.adoc`, which includes `deep/b.adoc`:

```asciidoc
// deep/b.adoc
include::gone.adoc[]

See {nope}.

|===
|a|b
|c
```

**1. Some warnings have no include chain.** All four warnings have `location.file` set to `b.adoc`. But only `MissingAttribute` has the chain in `location.start.file` (`["partials/a.adoc", "deep/b.adoc"]`). `IncludeSource`, `UnterminatedTable` and `TableIncompleteRow` have `start.file: None`, which `Position` documents as meaning the primary input.

**2. The chain has no include lines.** A diagnostic wants to say "included from `partials/a.adoc:3`, included from `page.adoc:6`". The chain gives the targets, but not where each `include::` directive is. Asguard currently searches the including file for the directive, which is a guess when a target uses attribute references or the same file is included twice.

Could each element of the chain carry the line and column of its include directive? Or could `ParseResult` expose the include sites another way?

**Smaller ask:** `WarningKind` has kebab-case names (`missing-attribute`, ...) in the private `emit_trace`. A public `WarningKind::code()` would give tools stable codes without parsing `Debug` output.
