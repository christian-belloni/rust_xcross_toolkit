# Toolchains

The UniFFI rules never hardcode a `uniffi-bindgen` binary: they read it from a
Bazel toolchain. This page covers the architecture, setup, version matching and
supported platforms. The generated API reference is in
[uniffi_toolchain.md](uniffi_toolchain.md).

## Architecture

```
//toolchains:uniffi_toolchain_type        the toolchain type
  └─ //toolchains:default_uniffi         toolchain instance (registered in MODULE.bazel)
       └─ uniffi_toolchain               provides ToolchainInfo(uniffi_bindgen = <executable>)
            └─ //tools/uniffi_bindgen:uniffi_bindgen   rust_binary, exec configuration
                 └─ @rust_xcross_toolkit_uniffi_bindgen_crates//...   crate hub
```

- `uniffi_toolchain` (`//toolchains:uniffi_toolchain.bzl`) carries a single executable,
  `uniffi_bindgen`, configured for the **exec** platform.
- `uniffi_bindgen` actions read it with
  `ctx.toolchains[UNIFFI_TOOLCHAIN_TYPE].uniffi_bindgen`.
- `//toolchains:default_uniffi` is the instance declared in this repository; a
  downstream project can register it or define its own. Alternatively the
  `uniffi` module extension downloads a prebuilt binary (see below).

## Setup

Toolchain registration only takes effect in the **root** module, so consumers
add:

```starlark
register_toolchains("@rust_xcross_toolkit//toolchains:default_uniffi")
```

A Rust toolchain must also be registered (the usual `rules_rs` setup) because the
CLI is compiled from source. No crate hub declaration is needed: the toolkit
declares its own hub and resolves it through its module's repo mapping.

### Prebuilt binaries

To skip compiling the CLI, download a prebuilt `uniffi-bindgen` for the host
platform from the toolkit's GitHub releases:

```starlark
uniffi = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:extensions.bzl", "uniffi")
uniffi.toolchain(version = "<toolkit version>")
use_repo(uniffi, "uniffi_bindgen_toolchain")

register_toolchains("@uniffi_bindgen_toolchain//:default")
```

`version` is the toolkit release whose binaries you want (the current release
is in `MODULE.bazel` / the GitHub releases page). No Rust toolchain is needed
for the CLI in this mode. Binaries are published
for the platforms in the release matrix (see `.github/workflows/release.yaml`);
on other platforms use the source toolchain. The URL and checksum can be
overridden per host triple, e.g. for a mirror or strict pinning:

```starlark
uniffi.toolchain(
    version = "<toolkit version>",
    urls = {"aarch64-apple-darwin": "https://example.com/uniffi-bindgen-<version>-aarch64-apple-darwin.tar.gz"},
    sha256s = {"aarch64-apple-darwin": "..."},
)
```

## How the CLI is built

`//tools/uniffi_bindgen` is a small Rust binary:

```rust
fn main() {
    uniffi::uniffi_bindgen_main()
}
```

Its `Cargo.toml` depends on `uniffi` with:

- `features = ["cli", "macro-scaffolding"]` - the CLI entry point,
- `default-features = false` - **`cargo-metadata` is deliberately disabled**.
  Library mode would otherwise shell out to `cargo metadata`, which fails under
  Bazel because there is no Cargo workspace.

The toolchain tag in `MODULE.bazel` sets `use_rust_redist = False`, so rules_rs
uses the official Rust distribution instead of hermeticbuild's mirror. The
toolchain is still downloaded; this is not a switch to a local toolchain.

## Version matching

`uniffi-bindgen` and the `uniffi` crate used by your Rust library check a
contract version at runtime. The CLI in this repository is pinned to the
`uniffi` version in `//tools/uniffi_bindgen:Cargo.toml` (currently 0.33).

If your library uses an incompatible `uniffi` version, generation fails with a
contract-version error. Two options:

1. Use a matching `uniffi` version in your library.
2. Define your own `uniffi_toolchain` pointing at a `uniffi-bindgen` binary built
   against your version, and register that instead of `//toolchains:default_uniffi`:

   ```starlark
   load("@rust_xcross_toolkit//toolchains:uniffi_toolchain.bzl", "declare_uniffi_toolchain")

   declare_uniffi_toolchain(
       name = "my_uniffi",
       uniffi_bindgen = "//path/to:my_uniffi_bindgen",
   )
   ```

   then `register_toolchains("//:my_uniffi")`.

## Supported versions and platforms

| Component | Supported |
| :-- | :-- |
| Bazel | >= 8.7 (`bazel_compatibility`), developed on 9.3.3 |
| rules_rs | 0.2.6 (tested; the crate-hub API is version sensitive) |
| Rust | 1.100.0 (tested; the toolchain tag pins it) |
| Exec platforms (bindgen runs on the host) | macOS arm64/x86_64, Linux GNU arm64/x86_64, Windows MSVC/gnullvm |
| Target triples in the hub | the above plus Android and iOS (for the examples) |

The exact triples are listed in the `crate.from_cargo(platform_triples = ...)`
call in `MODULE.bazel`. Add every triple that participates in your build.

## Troubleshooting

- **"No matching toolchain found"**: `register_toolchains(...)` is missing, or
  it was added to a dependency module instead of the root.
- **Contract version mismatch**: the CLI and the library's `uniffi` crate
  disagree; see [Version matching](#version-matching).
- **`cargo metadata` errors**: the CLI was rebuilt with default features; keep
  `default-features = false`.
- **Proc-macro errors while building the CLI** (e.g. `can't find crate for
  thiserror_impl`): usually a C++ toolchain/platform mismatch between exec and
  target configurations, often fixed by a different Rust toolchain version.
- Inspect what the rules run:

  ```sh
  bazel aquery 'mnemonic("UniffiGenerate", //...)'
  bazel query @rust_xcross_toolkit_uniffi_bindgen_crates//...
  ```
