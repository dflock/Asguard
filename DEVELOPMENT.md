# Developing Asguard

## Layout

| Path | What it is |
|---|---|
| `crates/core` (`asguard-core`) | Site Model, site include provider, build pipeline |
| `crates/render` (`asguard-render`) | acdc block renderers, MiniJinja templates, layouts |
| `crates/cli` (`asguard`) | The `asguard` command |
| `spike/` | The Phase 0 spike. Frozen, outside the workspace, and builds only with `refs/acdc` checked out |
| `refs/` | Reference checkouts (acdc, site content, themes). Ignored by git; nothing in the workspace needs it |

## Building

```sh
cargo build
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
```

Rust 1.99 or later. That's set by acdc's converter crates, which declare it (nlopes/acdc#720), not by Asguard; `acdc-parser` alone needs only 1.88.

The `highlighting` feature (on by default) adds giallo, which uses the C zstd library. `cargo build --no-default-features` builds with no C code.

## acdc

All acdc crates come from one pinned git revision, set in `[workspace.dependencies]` in `Cargo.toml`. To move the pin, change the `rev` on all three lines and build: Cargo updates `Cargo.lock`.

To build against a local checkout in `refs/acdc` instead:

```sh
git clone https://github.com/nlopes/acdc refs/acdc
cargo build --config .cargo/acdc-local.toml
git checkout Cargo.lock    # the patch rewrites it; don't commit that
```

The `acdc main` workflow does the same with acdc's `main` branch. If it fails it opens an issue.

## Checks

Development and testing are local. Before committing, run what CI would:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked --no-default-features
```

The GitHub workflows (`ci.yml`, `acdc-main.yml`) run only when started by hand from the Actions tab or with `gh workflow run`.

## Performance

Asguard is meant to be fast, so check that a change doesn't slow it down. Do this especially for parsing, rendering, writing files and dependency bumps such as the acdc pin:

```sh
python3 -I tools/perf/perf.py
```

It builds the current site and the 17,100-Page spike corpus with the release binary, then compares their time and memory with `tools/perf/baseline.json`. If anything is more than 10% worse, it fails. It takes about 80 s. See [`tools/perf/README.md`](tools/perf/README.md).

## Diagrams

The URL style diagrams in `docs/images/url-style-*.svg` come from real builds of a toy site. If you change how URLs work, such as `url_style`, `page_url` or `[static_urls]`, draw them again and commit the new SVGs with the change. The script builds the release binary first:

```sh
python3 -I tools/diagrams/url_styles.py
```

## Static binaries

The release target is `x86_64-unknown-linux-musl`; `aarch64` comes later. To build it:

```sh
sudo apt install musl-tools
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

## Licence

`MIT OR Apache-2.0`, like acdc: see `LICENSE-MIT` and `LICENSE-APACHE`.
