# rust_xcross_toolkit

Cross-platform Rust tooling for [Bazel](https://bazel.build).

The toolkit provides rules for
[UniFFI](https://mozilla.github.io/uniffi-rs/), the code generation library
that exposes a Rust library to Swift, Kotlin, Python and Ruby, and packaging,
signing and store upload rules for Windows, Android, iOS and macOS.

> **Status:** Swift, Kotlin/JVM, Android and Python binding targets are
> supported, together with packaging and store rules for Windows, Android, iOS
> and macOS. APIs may change without notice.

Documentation: [christian-belloni.github.io/rust_xcross_toolkit](https://christian-belloni.github.io/rust_xcross_toolkit/)

## Installation

Add the module to your `MODULE.bazel`:

```starlark
bazel_dep(name = "rust_xcross_toolkit", version = "0.7.0")

# Not on the Bazel Central Registry yet: fetch the GitHub release archive.
archive_override(
    module_name = "rust_xcross_toolkit",
    strip_prefix = "rust_xcross_toolkit-0.7.0",
    urls = ["https://github.com/christian-belloni/rust_xcross_toolkit/releases/download/v0.7.0/rust_xcross_toolkit-0.7.0.tar.gz"],
)
```

Then register the toolchains your build uses from your **root** module:

```starlark
register_toolchains(
    "@rust_xcross_toolkit//toolchains:default_uniffi",
    # Android only: your SDK-backed packaging toolchain (declared below).
    "//:android_packaging",
)
```

For Android, declare the packaging toolchain in a `BUILD.bazel` file and point
it at your Android SDK's tools (the file names come from your SDK repository):

```starlark
# BUILD.bazel (root of your workspace)
load("@rust_xcross_toolkit//toolchains:packaging_toolchain.bzl", "declare_android_packaging_toolchain")

declare_android_packaging_toolchain(
    name = "android_packaging",
    apksigner = "@androidsdk//:apksigner",
    zipalign = "@androidsdk//:zipalign",
)
```

- The `uniffi-bindgen` CLI is built from source through `rules_rs`, so you also
  need a registered Rust toolchain (the usual `rules_rs` setup). No crate hub
  declaration is needed: the toolkit declares its own and the toolchain
  resolves it from the toolkit's module. To use prebuilt `uniffi-bindgen`
  binaries instead, see [docs/toolchains.md](docs/toolchains.md).
- The toolkit registers its own Windows, Apple and store toolchains; only the
  Android packaging toolchain needs explicit registration because it uses your
  Android SDK's tools. Registrations from your root module take precedence.
  You still need your Android SDK toolchains registered by your own module.

## Usage

### UniFFI bindings

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:defs.bzl", "uniffi_kotlin_library", "uniffi_library", "uniffi_swift_library")

uniffi_library(
    name = "math",
    srcs = ["src/lib.rs"],
    crate_name = "math",
    compile_data = ["Cargo.toml"],  # read by the uniffi proc-macros
    deps = ["@crates//:uniffi"],
)

uniffi_swift_library(
    name = "math_swift",
    library = ":math",
    module_name = "math",
)

uniffi_kotlin_library(
    name = "math_kotlin",
    library = ":math",
)
```

`uniffi_library` builds the Rust library, then runs `uniffi-bindgen generate`
for every requested language. Its outputs are exposed through `UniffiInfo`.

`uniffi_swift_library` turns those outputs into a `swift_library`, including a
`cc_import` for the C FFI header and static library plus a `swift_interop_hint`
for the generated modulemap.

`uniffi_kotlin_library` turns them into a `kt_jvm_library` with JNA on the
compile classpath and the shared library in its runfiles (the Kotlin bindings
call the native code through JNA). At runtime, point `jna.library.path` at the
runfiles directory containing the shared library.

`uniffi_android_library` and `uniffi_python_library` are also exported from
`defs.bzl`; see the examples below.

Multi-crate libraries are supported: `uniffi_library` collects every UniFFI
crate linked into the library with an aspect over the Rust dependency graph, so
no crate list is needed. `uniffi_swift_library` compiles all generated Swift
sources into one module and exposes each crate's C FFI module through an
umbrella modulemap.

See [docs/toolchains.md](docs/toolchains.md) for the toolchain architecture,
version matching with your `uniffi` crate, supported platforms and
troubleshooting.

### Packaging

The `packaging/` rules turn native application rules into `AppPackageInfo`
artifacts for distribution on Windows, Android, iOS and macOS:

- **Windows**: `msix_bundle` (MSIX package), `msixbundle` (architecture
  bundle) and `appinstaller` (sideload and auto-update file).
- **Android**: `android_package` (APK) and `android_bundle` (AAB; feature
  modules are not supported yet).
- **Apple**: `ios_package` (IPA), `macos_pkg` (installer) and `macos_dmg`
  (disk image).

Every packaging rule returns `AppPackageInfo`, so downstream rules can consume
`artifact` and `metadata` uniformly. The Apple and Android rules also forward
`AppMetadataInfo` (bundle id, entitlements, merged manifest), which lets
consumers work from metadata without building the application.

Packaging executables come from platform toolchains - see
[Installation](#installation) for registration (Android needs yours; the rest
are registered by the toolkit).

Platform guides with full examples:
[docs/windows_packaging_guide.md](docs/windows_packaging_guide.md),
[docs/android_packaging_guide.md](docs/android_packaging_guide.md) and
[docs/apple_packaging_guide.md](docs/apple_packaging_guide.md).

### Signing

- `signing_config` declares certificate or keychain credentials shared by the
  Windows and macOS signing rules.
- **Windows**: `sign_msix` signs MSIX packages and bundles (hermetic jsign
  signer by default; `signtool_signer` is optional).
- **Android**: `android_signing_config` + `sign_android` zipalign and sign APKs
  with `apksigner`, and sign AABs with the JDK signer.
- **Apple**: `appstore_credentials` declares App Store Connect API keys, used
  by `notarize` for notarization and by the store rules.

Signing actions are `no-cache`/`no-remote`, and passwords are read from
`password_env` or from a file via `password_path`.

Credential acquisition (certificates, keystores, store API keys) is documented
in [docs/credentials.md](docs/credentials.md).

### Store uploads

- `store_upload` (with `play_upload`, `appstore_upload` and
  `microsoft_store_upload`) produces a hermetic upload plan; the `store_upload`
  tool publishes it.
- `store_status` (with `play_status`, `appstore_status` and
  `microsoft_store_status`) writes a read-only JSON report for an application's
  store entry, plus a runnable `<name>_summary` target. It reads only the
  packaging metadata, so the application is never built.
- `store_credentials` (with `play_credentials`, `appstore_credentials` and
  `microsoft_store_credentials`) declares the store credentials.

## How it works

- **Library mode.** `uniffi-bindgen` reads metadata embedded in the compiled
  library. That metadata is platform- and architecture-independent, so bindings
  can be generated from a host build while the real artifacts are cross-compiled.
- **No Cargo workspace.** UniFFI normally uses `cargo metadata` to find each
  crate's `uniffi.toml` and UDL files. Bazel has no Cargo workspace, so the rules
  stage crate roots and pass a `[crate-roots]` global config instead.
- **Hermetic CLI.** The bindgen tool is built without the `cargo-metadata`
  feature, so it never shells out to Cargo, and formatting is disabled
  (`--no-format`) since formatters are not hermetic inputs.
- **Metadata from the linked artifact.** Swift targets read metadata from the
  static archive they link against; other languages read it from the shared
  library they ship.
- **Multi-crate.** An aspect over the Rust dependency graph collects every crate
  that depends on `uniffi`; bindings are generated for all of them, one module
  per crate.
- **Providers, not outputs.** Packaging rules forward `AppPackageInfo` (and
  `AppMetadataInfo` where the platform can supply it), and the store status
  rules read only those providers - so querying a store never builds the
  application.
- **Hermetic tools.** Every executable a rule runs comes from a Bazel toolchain
  in `toolchains/`, not from the host (macOS packaging is the exception: it
  shells out to the system `pkgbuild`, `productbuild` and `hdiutil`).
- **Secrets stay out of the build.** Certificates and keystores are injected
  from the environment, passwords come from `password_env` or an
  execution-time `password_path` file, and signing or uploading actions are
  `no-cache`/`no-remote`.
- **Plans are hermetic, publishing is not.** `store_upload` writes a diffable
  JSON plan at build time; the network upload is a separate, manual step run
  through the `store_upload` tool.

## Repository layout

```
rust_xcross_toolkit/uniffi/    UniFFI rules, adapters and the uniffi toolchain extension
rust_xcross_toolkit/packaging/  packaging rules: windows, android, apple
rust_xcross_toolkit/signing/    signing rules: windows, android, apple notarization
rust_xcross_toolkit/store/      store credentials, uploads and status
toolchains/            uniffi, packaging and store toolchain definitions
tools/                 helper binaries (bindgen, store_upload, packagers, signers)
examples/hello_world/  Swift and Kotlin end-to-end example
examples/android_app/  Android APK/AAB + emulator test
examples/ios_app/      iOS app + UI test
examples/python_app/   Python test
examples/multi_crate/  two Rust crates with external types and features
examples/windows_app/  Windows MSIX packaging example
examples/macos_app/    macOS pkg/dmg + notarization example
e2e/consumer/          downstream-consumption check
tests/                 smoke tests
```

## Development

```sh
bazel test //...
```

## Known limitations

- Swift, Kotlin/JVM, Android and Python adapters are implemented; Ruby is not
  yet.
- UDL-based crates are accepted (`udl` attribute) but proc-macros are the
  supported path.
- Multi-crate discovery assumes each crate depends on `uniffi` directly;
  crates that re-export it must be listed in `crate_names`.
- Swift targets require an Apple C++ toolchain (`apple_support`). The hermetic
  LLVM toolchain is a declared dependency but is not registered by default.
- Android feature modules are not supported by the packaging rules, and APK
  signing needs `apksigner`/`zipalign` from your Android SDK.
- macOS packaging runs only on macOS hosts (system tools); DMG creation needs
  unsandboxed execution (`--strategy=MacosDmg=local`).
- The App Store capability check needs a team API key: individual keys cannot
  query provisioning endpoints, so the check is reported as a
  `compatibility_error` instead.

## License

[MIT](LICENSE)
