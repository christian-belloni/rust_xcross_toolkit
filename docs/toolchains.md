# Toolchains

The UniFFI rules never hardcode a `uniffi-bindgen` binary: they read it from a
Bazel toolchain. This page covers the architecture, setup, version matching and
supported platforms. The generated API reference is in
[uniffi_toolchain.md](uniffi_toolchain.md).

## Architecture

```
//toolchains:uniffi_toolchain_type        the toolchain type
  ├─ @uniffi_bindgen_toolchain//:default  prebuilt host toolchain
  ├─ @uniffi_bindgen_toolchain_<triple>//:default   one per supported platform
  │    └─ uniffi_toolchain               provides ToolchainInfo(uniffi_bindgen = <downloaded executable>)
  │         exec_compatible_with = the binary's OS and CPU
  └─ //toolchains:source_built_uniffi_toolchain   source-built toolchain
       └─ uniffi_toolchain               provides ToolchainInfo(uniffi_bindgen = <executable>)
            └─ //tools/uniffi_bindgen:uniffi_bindgen   rust_binary, exec configuration
                 └ //rust_xcross_toolkit_uniffi_bindgen_crates//...   crate hub
```

- `uniffi_toolchain` (`//toolchains:uniffi_toolchain.bzl`) carries a single executable,
  `uniffi_bindgen`, configured for the **exec** platform.
- `uniffi_bindgen` actions read it with
  `ctx.toolchains[UNIFFI_TOOLCHAIN_TYPE].uniffi_bindgen`.

## Setup

The toolkit registers a prebuilt `uniffi-bindgen` toolchain for the current
release, so consumers register nothing. Registrations from the root module
still take precedence.

This repository builds the CLI from source: `.bazelrc` passes
`--extra_toolchains=//toolchains:source_built_uniffi_toolchain`, because the
current version's binaries don't exist until the release is published.

### Prebuilt binaries

The `uniffi` module extension downloads the prebuilt `uniffi-bindgen` archives
from the toolkit's GitHub releases. It creates one repository per supported
platform (`uniffi_bindgen_toolchain_<triple>`) plus the host repository
(`uniffi_bindgen_toolchain`), and each generated toolchain is constrained with
`exec_compatible_with` to the OS and CPU of its binary. Toolchain resolution
therefore picks the right binary for the **execution** platform - including a
remote Linux worker driven from a macOS machine - instead of running a foreign
binary.

The tag configures all of them:

- `version` defaults to the toolkit module's version. Override it (or the URL
  and checksum per host triple, e.g. for a mirror) with your own extension
  instance - use a distinct `name` if you also declare a toolchain:

  ```starlark
  uniffi = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:extensions.bzl", "uniffi")
  uniffi.toolchain(
      name = "my_uniffi_toolchain",
      version = "<toolkit version>",
      urls = {"aarch64-apple-darwin": "https://example.com/uniffi-bindgen-<version>-aarch64-apple-darwin.tar.gz"},
      sha256s = {"aarch64-apple-darwin": "..."},
  )
  use_repo(uniffi, "my_uniffi_toolchain")
  register_toolchains("@my_uniffi_toolchain//:default")
  ```

Binaries are published for the platforms in the release matrix (see
`.github/workflows/release.yaml`); on other platforms register the source-built
toolchain instead (it needs a Rust toolchain, the usual `rules_rs` setup). No
crate hub declaration is needed for it either: the toolkit declares its own hub
and resolves it through its module's repo mapping.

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
   against your version and register it (root registrations take precedence):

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
| Exec platforms (where bindgen runs) | macOS arm64/x86_64, Linux GNU arm64/x86_64, Windows gnullvm |
| Target triples in the hub | the above plus Android and iOS (for the examples) |

The exact triples are listed in the `crate.from_cargo(platform_triples = ...)`
call in `MODULE.bazel`. Add every triple that participates in your build.

## Remote execution

The rules are remote-execution safe where the work is portable:

- **Execution platforms must declare `@platforms//os` and `@platforms//cpu`.**
  Toolchain resolution matches those constraints; an exec platform without
  them cannot select the right prebuilt binary.
- Prebuilt toolchains (UniFFI bindgen, packaging, store, `codesign`) are
  registered once per platform and constrained to the OS/CPU of their binary.
  Source-built variants compile for the exec platform instead.
- Apple **native** packaging (host `pkgbuild`, `productbuild`, `hdiutil`) is
  constrained to macOS execution; the portable variant (`pkg_pack`,
  `dmg_pack`, `notary`) runs anywhere. Codesigning uses `rcodesign` through
  `rules_apple_codesign` on every host.
- Signing, notarization and store publishing are marked `no-remote`: they
  need local credentials or network state and stay on the invoking machine by
  design.
- Native DMG creation with `hdiutil` may need `--strategy=MacosDmg=local`; use
  the portable `dmg_pack` backend to keep it remote.
- App Store publishing through `altool` is macOS-only.

Do not rely on the invoking machine's environment. Prefer
`--action_env=DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` (or
the equivalent `--repo_env`) over inheriting it, and pass credentials through
files or named environment variables.

A typical remote configuration:

```starlark
build:remote --remote_executor=grpcs://remote.example.com
build:remote --remote_cache=grpcs://remote.example.com
build:remote --extra_execution_platforms=//platforms:linux_x86_64
build:remote --action_env=DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
```

`ci/remote_execution_check.py` fails when a rule action inherits the shell
environment (`use_default_shell_env`) without being marked `no-remote`.

## Cross-compiling to macOS from Linux

The Rust helper tools can be built for `aarch64-apple-darwin` and
`x86_64-apple-darwin` on a Linux host (this is how the macOS release binaries
are built). The `.bazelrc` `cross_macos` config selects the hermetic LLVM
toolchain with its macOS SDK, rules_rs's `cc_common.link` integration, and the
`Security` framework used by `secretctl`'s keyring crate:

```sh
bazel build -c opt //tools/secretctl:secretctl \
  --platforms=@build_bazel_apple_support//platforms:macos_arm64 \
  --config=cross_macos
```

`//tools/notary:notary --platforms=@build_bazel_apple_support//platforms:macos_x86_64
--config=cross_macos` builds the Intel binary the same way. `llvm` is a dev
dependency of this module; a downstream module cross-compiling needs to add
`bazel_dep(name = "llvm", version = "0.8.28")` itself.

rules_apple targets (`macos_application`, `ios_application`, Swift) still
need a macOS host and Xcode; only the Rust tools are cross-compiled.

## Troubleshooting

- **"No matching toolchain found"**: `register_toolchains(...)` is missing, or
  it was added to a dependency module instead of the root.
- **`Exec format error` on a remote worker**: the toolchain ran a binary for
  another OS/CPU. Check that the execution platform declares `@platforms//os`
  and `@platforms//cpu` constraints and that a toolchain for that platform is
  registered (the toolkit registers all supported ones).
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
