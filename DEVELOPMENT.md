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

Rust 1.98 or later. That's set by acdc's converter crates, not by Asguard; `acdc-parser` alone needs only 1.88.

The `highlighting` feature (on by default) adds giallo, which uses the C zstd library. `cargo build --no-default-features` builds with no C code.

## acdc

All acdc crates come from one pinned git revision, set in `[workspace.dependencies]` in `Cargo.toml`. To move the pin, change the `rev` on all three lines and build: Cargo updates `Cargo.lock`.

To build against a local checkout in `refs/acdc` instead:

```sh
git clone https://github.com/nlopes/acdc refs/acdc
cargo build --config .cargo/acdc-local.toml
git checkout Cargo.lock    # the patch rewrites it; don't commit that
```

The `acdc main` workflow does the same with acdc's `main` branch every day. If it fails it opens an issue, but it never blocks `main`.

## Static binaries

CI builds `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`, each on a native runner with `musl-tools`. To build the x86_64 binary locally:

```sh
sudo apt install musl-tools
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

## Licence

`MIT OR Apache-2.0`, like acdc: see `LICENSE-MIT` and `LICENSE-APACHE`.
