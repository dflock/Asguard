# parser: supply attribute defaults that behave like document entries

**Type:** feature request · **Crate:** `acdc-parser` · **Repository:** nlopes/acdc

Checked at `bccfd58ff`. A site generator gives every page in a folder the attributes from that folder's `_attributes.adoc`. Asguard parses the file, reads each `DocumentAttributeValue`, and passes the values to the page's parse with `OptionsBuilder::with_default_attribute`.

The page then treats them differently from the same entries in its own header:

```asciidoc
:amp: Fish & Chips
:lt: a < b
:url-x: https://example.test/?a=1&b=2
:raw: pass:[<b>raw</b>]

{amp} {lt} {url-x}[link] {raw}
```

| Value | In the page's header | As a default from `text()` | As a default, escaped from `parts()` |
|---|---|---|---|
| `amp` | `Fish &amp; Chips` | `Fish & Chips` | `Fish &amp; Chips` |
| `lt` | `a &lt; b` | `a < b` (markup) | `a &lt; b` |
| `url-x` as a link target | `?a=1&amp;b=2` | `?a=1&amp;b=2` | `?a=1&amp;amp;b=2` |
| `raw` | `<b>raw</b>` | `<b>raw</b>` | `<b>raw</b>` |

Inserting a caller-supplied value as it is matches Asciidoctor's API and `-a` attributes, so that isn't the problem. But no single string gives a default the context-sensitive behaviour of a document entry, which keeps its parts and escapes them where it's used.

Could `OptionsBuilder` accept a default that keeps a `DocumentAttributeValue` as it is? For example `with_default_entry(name, &DocumentAttributeValue)`, or `with_default_entries(&str)` that parses attribute entry lines. With either, folder attribute files would behave exactly like header entries. Asguard currently passes the text and warns on a `<`, `>` or bare `&` outside a URL.
