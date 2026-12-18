# parser: include warnings drop the `IncludeSourceProvider` error message

**Type:** small improvement · **Crate:** `acdc-parser`

## Summary

When a custom `IncludeSourceProvider` returns a recoverable error, the parser reports its own warning and usually drops the provider's message. An application that restricts includes can't tell the author *why* one failed, unless its provider keeps a separate record and matches it to the warning.

Checked on `main` at `c09d018db` (2026-12-13).

## Example

This provider only allows files inside a site folder, after resolving symlinks:

```rust
use acdc_parser::{
    IncludeLoader, IncludeSource, IncludeSourceError, IncludeSourceErrorKind as Kind,
    IncludeSourceTarget, Options, SafeMode, parse_file,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new("site").canonicalize()?;
    let provider = move |target: &IncludeSourceTarget| {
        let IncludeSourceTarget::File(path) = target else {
            return Err(IncludeSourceError::new(Kind::Unsupported, "local files only"));
        };
        let real = path
            .canonicalize()
            .map_err(|e| IncludeSourceError::new(Kind::NotFound, e.to_string()))?;
        if !real.starts_with(&root) {
            return Err(IncludeSourceError::new(
                Kind::Unavailable,
                "include outside the site folder",
            ));
        }
        std::fs::read(real)
            .map(IncludeSource::from_bytes)
            .map_err(|e| IncludeSourceError::new(Kind::Unavailable, e.to_string()))
    };
    let options = Options::builder()
        .with_safe_mode(SafeMode::Unsafe)
        .with_include_loader(IncludeLoader::custom(provider))
        .build()?;
    for warning in parse_file("site/main.adoc", &options)?.warnings() {
        println!("{warning}");
    }
    Ok(())
}
```

`site/main.adoc`, where `outside.adoc` exists next to `site/`, and
`partials/link.adoc` is a symlink to it:

```asciidoc
= Main

include::../outside.adoc[]

include::partials/link.adoc[]
```

Output, with the start of the paths shortened:

```text
main.adoc: line: 3, column: 1: include file not readable: /work/site/../outside.adoc
main.adoc: line: 5, column: 1: include file not readable: /work/site/partials/link.adoc
```

Both files exist and are readable. "include outside the site folder" doesn't appear anywhere in the result.

In `Safe` and `Server` modes the parser handles `../outside.adoc` itself, before calling the provider. The symlink still reaches the provider, and gives the same warning as above.

## What happens to each error kind

| Error kind | File target | URI target |
|---|---|---|
| `NotFound` | Message dropped | Message dropped |
| `Unavailable` | Message dropped | Message dropped |
| `Unsupported` | Message dropped | Message included in the warning |
| `Fatal` | Parse fails; message available from `Error::source()` | Same |

The code is in `read_local_content` and `read_content_from_url` (`acdc-parser/src/preprocessor/include.rs`).

The built-in provider is affected too. For a file without read permission, it puts the OS error in its `IncludeSourceError`, but the warning says only "include file not readable".

## Proposal

Add the provider's message to the warning:

```text
main.adoc: line: 3, column: 1: include file not readable: /work/site/../outside.adoc: include outside the site folder
```

This seems consistent with #590, which says that warnings built from errors still include the cause text. The warning would then be longer than Asciidoctor's, which stops at the path.

If you'd rather keep the text as it is, a structured field would work just as well for me. For example, a dedicated `WarningKind` for failed includes could carry the target, the `IncludeSourceErrorKind` and the provider's message.
