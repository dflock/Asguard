# converters: declare the Rust version they need (1.98)

**Type:** bug · **Crates:** `acdc-converters-core`, `acdc-converters-html` · **Repository:** nlopes/acdc

**Filed:** nlopes/acdc#714 (2026-12-27). **Closed** by nlopes/acdc#720 (2026-12-29): the converters, and every other unpublished workspace crate, declare `rust-version = "1.99"`, because the manpage converter needs an API stabilised in 1.99. Asguard moved to 1.99 with the pin at `a380ab974`.

`acdc-parser` declares `rust-version = "1.88"`, but the converter crates declare none and need Rust 1.98. A downstream crate that trusts the parser's MSRV gets a compile error instead of Cargo's clear "requires rustc 1.98" message.

Checked at `bccfd58ff`, building `acdc-converters-html` with `highlighting`:

| Rust | Result |
|---|---|
| 1.88, 1.94 | `Vec::push_mut` is unstable (`converters/core/src/pipeline/timing.rs:70`) |
| 1.95–1.97 | `map_or_default` is unstable (`converters/html/src/syntax.rs:308`) |
| 1.98 | Builds |

The `check-parser-msrv` CI job checks only `acdc-parser`, so this isn't caught.

Could the converters set `rust-version = "1.98"` (or whatever you intend to support), with the MSRV job checking them too?
