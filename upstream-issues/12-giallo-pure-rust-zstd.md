# Use a pure-Rust zstd decoder for `Registry::load`

**Type:** feature request · **Crate:** `giallo` 0.6.0 · **Repository:** getzola/giallo

The `dump` feature depends on `zstd`, which builds the C library through `zstd-sys`. Loading a dump only needs to decompress (`Registry::load`, `src/registry.rs:701`); compression is needed only to build one (`src/registry.rs:690`).

Because of this, every crate that loads the built-in grammars needs a C compiler for its target. For example, acdc enables `dump` for source highlighting, so a static `x86_64-unknown-linux-musl` build of an acdc-based tool fails without `musl-gcc`:

```text
error: failed to run custom build command for `zstd-sys v2.2.0+zstd.1.6.0`
  failed to find tool "x86_64-linux-musl-gcc"
```

Would you accept a change that decompresses with [`ruzstd`](https://crates.io/crates/ruzstd), a pure-Rust decoder, and keeps `zstd` only for building dumps (for example behind `tools`)? Then loading the built-in grammars would need no C.
