# parser: report references to undefined attributes (`attribute-missing=warn`)

**Type:** feature request · **Crate:** `acdc-parser`

## Summary

A reference to an undefined attribute in body text, such as `{product-nmae}`, stays in the output as literal text with no warning, even with `attribute-missing=warn`. Asciidoctor logs a warning for each one with that setting, and Antora turns it on by default.

acdc already supports `attribute-missing` in **include directives**: `skip`, `drop`, `drop-line` and `warn` all work there (`acdc-parser/src/preprocessor/include/attributes.rs`). Body text ignores the setting, so all four values give the same output. Checked on `main` at `c09d018db` (2026-12-13).

## Example

```asciidoc
= Example
:attribute-missing: warn

include::{nope}/x.adoc[]

A {missing-attr} body ref.
```

`acdc convert -e` warns about the include, but not about the body reference (output abridged):

```text
⚠ include dropped due to missing attribute: include::{nope}/x.adoc[]
  ╭─[a.adoc:4:1]
⚠ skipping reference to missing attribute: nope
```

```html
<p>Unresolved directive in a.adoc - include::{nope}/x.adoc[]</p>
<p>A {missing-attr} body ref.</p>
```

The result is the same with `-a attribute-missing=warn` on the command line.

For the body reference, Asciidoctor keeps the same text and logs `skipping reference to missing attribute: missing-attr`.

## Real-world impact

I ran an existing 140-page site through both processors with `attribute-missing=warn`. It was written for Pelican, which fills in its own `{static}` placeholder, so to an AsciiDoc processor that's a reference to an undefined attribute. It accounts for 158 of the 161 warnings below.

| Processor | Missing-attribute warnings |
|---|---|
| Asciidoctor.js 2.2.9 (Asciidoctor 2.0.23) | 161, on 49 pages |
| acdc | 0 |

The acdc output contains broken markup such as `<img src="{static}/images/pages/404-error.png" ...>`, and nothing in its diagnostics points to it. I only found these by scanning the rendered HTML.

## Proposal

Apply the `attribute-missing` policy that include directives already use to references in body text, with Asciidoctor's values:

| Value | Behaviour |
|---|---|
| `skip` (default) | Keep the reference as literal text, as today |
| `drop` | Remove the reference |
| `drop-line` | Remove the line containing the reference |
| `warn` | Keep the reference and add a located warning, such as a new `WarningKind::MissingAttribute { name }` |

It would help if the warning carried the reference's source location, including include chains, through `ParseResult::warnings()` like other warnings. (Asciidoctor's own message for body references has no location.) As in Asciidoctor, these shouldn't warn: escaped references (`\{name}`), `pass:[]` and `++...++` passthroughs, and blocks without attribute substitution, such as a plain listing.

`CompatibilityMode::attribute_references(text)`, new on `main`, already finds unescaped references with their byte ranges. It works on plain text, so an application can build its own check, but it has to work out which text had attribute substitution applied and which names were defined at that point.

A structured warning would also let `--fail-on-warnings` catch these in CI.
