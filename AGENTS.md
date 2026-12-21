# AGENTS.md

Instructions for an AI agent **using** `rust_xcross_toolkit` from a downstream Bazel
project. (For how this repository is built, see `README.md`.)

> Contributing to this repository? See `rust_xcross_toolkit/AGENTS.md` for the
> rules and `tools/AGENTS.md` for the helper tools.

## What this ruleset does

Bazel rules for:

1. **UniFFI bindings** - generate Swift/Kotlin/Python/Ruby from a Rust library and
   adapt them to native rules (Swift, Kotlin/JVM, Android, Python).
2. **Packaging & deployment** - Windows MSIX, Android APK/AAB, iOS IPA,
   macOS pkg/dmg, signing, and store uploads (Play, App Store, Microsoft Store).

Use **edition 2024** for Rust crates you build with it.

## Setup in the consumer module

```starlark
# MODULE.bazel
bazel_dep(name = "rust_xcross_toolkit", version = "1.0.10")

# Not on the Bazel Central Registry yet: use the GitHub release archive.
archive_override(
    module_name = "rust_xcross_toolkit",
    strip_prefix = "rust_xcross_toolkit-1.0.10",
    urls = ["https://github.com/christian-belloni/rust_xcross_toolkit/releases/download/v1.0.10/rust_xcross_toolkit-1.0.10.tar.gz"],
)

# rules_apple_codesign is not on the Bazel Central Registry either.
bazel_dep(name = "rules_apple_codesign", version = "1.0.0")

archive_override(
    module_name = "rules_apple_codesign",
    strip_prefix = "rules_apple_codesign-1.0.0",
    urls = ["https://github.com/christian-belloni/rules_apple_codesign/releases/download/v1.0.0/rules_apple_codesign-1.0.0.tar.gz"],
)

```

- No toolchain registration is needed: the toolkit registers a prebuilt
  `uniffi-bindgen` toolchain, plus its packaging and store toolchains.
  Registrations from the root module take precedence.
  `//toolchains/native` (native codesign, macOS) is preferred over
  `//toolchains/portable` (prebuilt rcodesign + pkg_pack + dmg_pack, any host).
- A `rules_rs` Rust toolchain is still needed to build the toolkit's Rust tools
  (and the CLI when you use the source-built toolchain).
- For Android packaging an `@androidsdk` repository (with its toolchains
  registered) must be visible from the root module - the packaging toolchain
  reads `apksigner`/`zipalign` from the Android SDK toolchain.
- On hosts without a prebuilt binary, register the source-built toolchains
  instead:

```starlark
register_toolchains("@rust_xcross_toolkit//toolchains:source_built_uniffi_toolchain")
register_toolchains("@rust_xcross_toolkit//toolchains/portable_source_built:all")
```

## UniFFI bindings

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:defs.bzl",
     "uniffi_android_library", "uniffi_kotlin_library", "uniffi_library",
     "uniffi_python_library", "uniffi_swift_library")

uniffi_library(
    name = "math",
    srcs = ["src/lib.rs"],
    crate_name = "math",
    compile_data = ["Cargo.toml"],   # the uniffi proc-macros read it
    languages = ["swift", "kotlin"],
    deps = ["@crates//uniffi"],
)

uniffi_swift_library(name = "math_swift", library = ":math")
uniffi_kotlin_library(name = "math_kotlin", library = ":math")
```

- Each crate in the compiled library gets its own generated module; the rule collects them automatically with an aspect.
- Swift consumes the static library; other languages consume the shared library.
- `languages` controls which bindings are generated (only generate what you use).

## Packaging

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "msix_bundle")

msix_bundle(
    name = "app_msix",
    assets = ["assets/StoreLogo.png", "assets/Square44x44Logo.png", "assets/Square150x150Logo.png"],
    executable = "app.exe",
    identity_name = "com.example.app",
    payload = {":app": "app.exe"},
)
```

- Windows: `msix_bundle`, `msixbundle`, `appinstaller`, `signing_config` + `sign_msix`
  (hermetic jsign signer by default; optional `signtool_signer`).
- Android: `android_package` (APK), `android_bundle` (AAB), `android_signing_config` + `sign_android`.
- Apple: `ios_package`, `macos_pkg`, `macos_dmg`, `appstore_credentials` + `notarize`.
- All packaging rules return `AppPackageInfo` (from
  `@rust_xcross_toolkit//rust_xcross_toolkit/packaging:providers.bzl`), so downstream
  rules can consume `artifact` and `metadata` uniformly.

Platform notes:

- Android packaging needs `--config=android_arm64` (Apple Silicon) or
  `--config=android_x86_64` (Linux/Intel) plus the Android SDK toolchains.
- iOS needs an iOS simulator platform, e.g. `--platforms=<your ios_sim platform>`.
- macOS packaging runs on a macOS host; DMG creation needs unsandboxed
  execution (`--strategy=MacosDmg=local`).
- MSIX packaging is cross-platform (it is just an OPC zip).

## Signing and secrets

- Certificates/keystores are injected by module extensions from environment
  variables (`signing` reads `$SIGNING_CERTIFICATE_PATH`), never committed.
- Passwords are read from environment variables named by `password_env` (for
  example `--action_env=SIGNING_CERT_PASSWORD`) or from a file read at
  execution time (`password_path`, preferred). They never appear in argv.
- Signing and uploading actions are `no-cache`/`no-remote`.

## Store uploads

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:upload.bzl", "play_upload")

play_upload(
    name = "play_plan",
    artifact = ":app_aab",
    credentials = ":play_credentials",
    settings = {"package_name": "com.example.app"},
)
```

- `store_upload` (and the `play_upload`/`appstore_upload`/`microsoft_store_upload`
  macros) produce a hermetic JSON upload **plan**.
- The `store_upload` Rust tool has a `publish` subcommand for the actual,
  non-hermetic upload; use it from a manual, network-enabled test target.

## Gotchas

- Platform examples in this ruleset are tagged `manual`; downstream targets that
  need platform flags should be too, or `bazel test //...` breaks on other hosts.
- Toolchains registered by dependencies are honored, but register the ones you
  configure (Rust, Android SDK) in the root module - its registrations win.
- `AppPackageInfo.metadata["artifact_kind"]` identifies the artifact (`msix`,
  `aab`, `ipa`, `pkg`, ...); store rules rely on it.
- Read the generated API docs under `docs/` in the ruleset for exact attributes.
