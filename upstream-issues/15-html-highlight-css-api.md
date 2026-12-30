# html: expose the class-based highlight stylesheet

**Type:** feature request · **Crate:** `acdc-converters-html` · **Repository:** nlopes/acdc

Checked at `bccfd58ff`. With `:highlight-css: class`, acdc writes the token colours as CSS:

- in a `<style>` block in a standalone document's head;
- or, with `linkcss`, as `acdc-highlight.css` next to the output file, from `convert_to_file`.

A site generator renders every page in embedded mode, so neither happens. It writes one stylesheet for the whole site and links to it from its own layouts. The function that makes the CSS, `syntax::highlight_css`, is `pub(crate)`. `convert_to_file` with `linkcss` would write it, but only beside an HTML file that it also writes, and it prints `Generated … file` to standard output. So a generator would have to write a scratch page and then delete it.

Asguard currently converts an empty standalone document, with `stylesheet` and `webfonts` unset, and takes the CSS out of the one `<style>` block in its head. That depends on the head's layout, which can change.

Could the converter expose the stylesheet for the settings it would use? For example:

```rust
impl Converter<'_> {
    /// The class-based highlight CSS for these document attributes, or
    /// `None` when highlighting is off or `highlight-css` isn't `class`.
    pub fn highlight_stylesheet(
        &self,
        attributes: DocumentAttributesRef<'_>,
        diagnostics: &mut Diagnostics<'_>,
    ) -> Result<Option<String>, Error>;
}
```

It would resolve `highlight-style` (including light and dark pairs) and the contrast setting the same way the head does, and report unknown themes through `diagnostics`. Exporting the `HIGHLIGHT_STYLESHEET` file name would also help, so that a generator's links match acdc's.
