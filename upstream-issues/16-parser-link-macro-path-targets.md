# parser: `link:` rejects targets with `%`, `?`, `~`, `+` and other URL characters

**Type:** bug · **Crate:** `acdc-parser` · **Repository:** nlopes/acdc

Checked at `a380ab974`. A `link:` macro whose target isn't a URL with a scheme is left as plain text if the target contains a character outside a small filename set:

```asciidoc
A link:/files/My%20CV.pdf[CV]
B link:/search?q=a[search]
C link:file(1).pdf[file]
D link:/a~b[tilde]
E link:/a+b[plus]
F link:#here[here]
G link:/a#b.c[dotted fragment]
H link:/files/MyCV.pdf[CV]
I link:++/files/My%20CV.pdf++[CV]
J https://example.com/a%20b[url]
```

acdc links only H, I and J. A to G come out as text, for example `link:/files/My%20CV.pdf[CV]`, with no warning. Asciidoctor links all ten: its link macro accepts any target that doesn't start with `:` or whitespace and doesn't contain whitespace or `[`.

The cause is that `link_macro_source()` (`grammar/inlines/peg.rs:1359`) goes through `source()`, whose `path()` branch uses `path_char()` (`peg.rs:2571`). That set is ASCII letters, digits, `{ } _ - . / \` and non-ASCII. `path_fragment()` (`peg.rs:2521`) then allows `#` followed by letters, digits, `_` and `-` only. So:

- `%`, `?`, `&`, `=`, `+`, `~`, `(`, `)`, `@` and `!` end the target, and the macro doesn't match;
- `link:#here[]` has no path before the fragment, so `path()` matches nothing;
- a fragment with a `.` or `:` in it doesn't match either.

Percent-encoded paths are common in sites converted from other tools, and `link:#id[]` is the usual way to link to an anchor with custom text when `<<id,text>>` isn't wanted.

Could `link:` targets accept what Asciidoctor accepts, for example `link_target_char()` (`peg.rs:1391`), which is already defined and allows everything except `[` and whitespace? `image:` targets could stay as they are, since `media_path_char()` already allows `%`.

Two smaller points:

- A `link:` that fails to match is silent. `with_unknown_block_macro_warnings` only covers block macros, so nothing tells the author that the link is shown as text.
- `path()`'s doc says "ASCII input uses a conservative filename set", which is right for include and image paths but surprising for links.
