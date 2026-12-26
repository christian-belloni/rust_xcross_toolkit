# rust_xcross_toolkit

[![CI](https://github.com/christian-belloni/rust_xcross_toolkit/actions/workflows/ci.yaml/badge.svg)](https://github.com/christian-belloni/rust_xcross_toolkit/actions/workflows/ci.yaml)

Cross-platform Rust tooling for [Bazel](https://bazel.build).

The toolkit provides rules for
[UniFFI](https://mozilla.github.io/uniffi-rs/), the code generation library
that exposes a Rust library to Swift, Kotlin, Python and Ruby, and packaging,
signing and store upload rules for Windows, Android, iOS and macOS.

> **Status:** Swift, Kotlin/JVM, Android and Python binding targets are
> supported, together with packaging, signing and store rules for Windows,
> Android, iOS and macOS. The public Bazel API follows
> [semver](docs/compatibility.md) from 1.0. macOS and Linux are supported
> hosts; Windows is best effort.

Documentation: [christian-belloni.github.io/rust_xcross_toolkit](https://christian-belloni.github.io/rust_xcross_toolkit/)

New here? Start with the [getting started guide](docs/getting_started.md),
which follows the full-stack example from a Rust core to signed and uploaded
apps. Apple codesigning lives in the companion module
[rules_apple_codesign](https://github.com/christian-belloni/rules_apple_codesign);
the generic signing configuration stays here.

## Installation

Add the module to your `MODULE.bazel`:

```starlark
bazel_dep(name = "rust_xcross_toolkit", version = "2.0.4")

# Not on the Bazel Central Registry yet: fetch the GitHub release archive.
archive_override(
    module_name = "rust_xcross_toolkit",
    strip_prefix = "rust_xcross_toolkit-2.0.4",
    urls = ["https://github.com/christian-belloni/rust_xcross_toolkit/releases/download/v2.0.4/rust_xcross_toolkit-2.0.4.tar.gz"],
)

# rules_apple_codesign is not on the Bazel Central Registry either.
bazel_dep(name = "rules_apple_codesign", version = "2.0.0")

archive_override(
    module_name = "rules_apple_codesign",
    strip_prefix = "rules_apple_codesign-2.0.0",
    urls = ["https://github.com/christian-belloni/rules_apple_codesign/releases/download/v2.0.0/rules_apple_codesign-2.0.0.tar.gz"],
)
```

No toolchain registration is needed: the toolkit registers a prebuilt
`uniffi-bindgen` toolchain for the current release, plus its packaging and store
toolchains. For packaging, `//toolchains/native` (host Apple tools, macOS only)
is preferred over `//toolchains/portable` (prebuilt `pkg_pack`, `dmg_pack`
and `notary`, any host). Codesigning always uses `rcodesign` from
`rules_apple_codesign`.

- To build the CLI from source instead (for example on a host without a
  prebuilt binary), register
  `@rust_xcross_toolkit//toolchains:source_built_uniffi_toolchain` and a Rust
  toolchain (the usual `rules_rs` setup). See
  [docs/toolchains.md](docs/toolchains.md).
- To build the packaging tools from source instead, register
  `@rust_xcross_toolkit//toolchains/portable_source_built:all` (also
  needs a Rust toolchain).
- Register either toolchain from your root module to override the toolkit's
  defaults.
- For Android packaging, an `@androidsdk` repository (with its toolchains
  registered) must be visible from your root module - the packaging toolchain
  takes `apksigner`/`zipalign` from the Android SDK toolchain.

## Usage

### Secret store

The toolkit ships a zero-knowledge secrets service (`secret_store` server,
`secretctl` client) and a Bazel extension that fetches and decrypts secrets at
build time:

```starlark
secrets = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:extensions.bzl", "secrets")
secrets.team(name = "app_secrets", team = "my_team", all = True)
use_repo(secrets, "app_secrets")
```

The repository rule decrypts locally: export `SECRETCTL_KEY_PATH`,
`SECRETCTL_CREDENTIALS` and `SECRETCTL_PASSWORD` (or `SECRETCTL_PASSWORD_PATH`).
`SECRETCTL_CA_CERT` optionally pins the server's TLS certificate;
`SECRETCTL_TLS_ROOTS=platform` trusts the operating system trust store (macOS
Keychain, Windows certificate store, Linux system certificates) instead of the
built-in Mozilla roots.
Secret names are hierarchical, so `apple/...` becomes `@app_secrets//:apple/...`.

#### Set up a team and upload secrets

If `secretctl` is not installed, run it from the prebuilt toolchain with
`bazel run @secretctl_toolchain//:secretctl -- <command>` (for example
`bazel run @secretctl_toolchain//:secretctl -- keygen`).

```sh
# Server: create the first admin and run it (TLS is up to your proxy).
secret_store create-admin --config config.json --email admin@example.com
secret_store serve --config config.json

# Every user: create an identity (protected by your passphrase) and sign in.
secretctl keygen
secretctl login --server https://secrets.example.com --email admin@example.com

# Publish your public key so teammates can wrap the team key for you.
secretctl publish-key

# The first admin creates the team (it generates the team key).
secretctl team create --team my_team

# Invite a member (they publish their key first), then grant them the team key.
secretctl team invite --team my_team --email dev@example.com
secretctl team grant --team my_team --email dev@example.com

# Upload and read secrets (encrypted locally with the team key).
secretctl put --team my_team --secret apple/developer-id-application.p12 --input cert.p12
secretctl list --team my_team
secretctl get --team my_team --secret apple/developer-id-application.p12 --output cert.p12

# After removing a member, rotate the team key.
secretctl team rotate --team my_team

# Apple: create a Developer ID certificate, pair it into a p12 and store it.
secretctl apple issue --team my_team --type developer-id-application \
    --asc-key AuthKey_ABC123.p8 --key-id ABC123 --issuer 00000000-0000-0000-0000-000000000000

# Apple: create (or reuse) a profile, validate it and store it with its metadata.
# --all-devices includes every device already registered for the platform.
secretctl apple profile --team my_team --bundle-id com.example.app --kind app-store \
    --asc-key AuthKey_ABC123.p8 --key-id ABC123
secretctl apple profile --team my_team --bundle-id com.example.app --kind ad-hoc \
    --devices devices.txt --asc-key AuthKey_ABC123.p8 --key-id ABC123

# Apple: import an existing profile; its name is inferred from its contents.
secretctl apple import --team my_team --input profile.mobileprovision
```

The identity lives in `~/.config/secretctl/identity.key` and the session in
`~/.config/secretctl/credentials.json` (override with `--key` and
`--credentials`). The session file only names the server and user: the bearer
token is kept in the platform keychain (an explicit `--credentials` file keeps
it in that 0600 file for CI). Passwords are read from `SECRETCTL_PASSWORD` or
`--password-path`, never from the command line.

#### Apple conventions

| Secret name | Content |
| :-- | :-- |
| `apple/developer-id-application.p12` / `.password` | Developer ID Application certificate and password |
| `apple/developer-id-installer.p12` / `.password` | Developer ID Installer certificate and password |
| `apple/asc-key.p8` | App Store Connect API key |
| `apple/profiles/<team-id>/<bundle-id>/app-store.mobileprovision` | iOS profiles per kind (`app-store`, `development`, `ad-hoc`) |
| `apple/profiles/<team-id>/<bundle-id>/mac-app-store.provisionprofile` | macOS profiles per kind (`mac-app-store`, `mac-development`, `mac-direct`) |
| `apple/profiles/<team-id>/<bundle-id>/app-store.metadata.json` | Expiry, bundle, team and certificate fingerprints of the profile |

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:apple.bzl", "apple_profile", "apple_signing", "apple_signing_config", "appstore_credentials_from_signing")

apple_signing(
    name = "signing",
    asc_issuer_id = "00000000-0000-0000-0000-000000000000",  # omit for individual keys
    asc_key_id = "ABC123",
    bundle_id = "com.example.app",
    secrets = "@app_secrets",
    team_id = "TEAM1234",
)
apple_signing_config(name = "installer_signing", signing = ":signing", role = "installer")
appstore_credentials_from_signing(name = "appstore_credentials", signing = ":signing")
apple_profile(name = "appstore_profile", signing = ":signing", kind = "app-store")
# ios_application(..., provisioning_profile = ":appstore_profile")
```

#### Android conventions

| Secret name | Content |
| :-- | :-- |
| `android/keystore.jks` | Team keystore (one keystore can sign many apps) |
| `android/keystore.password` | Keystore password |
| `android/keys/<alias>.password` | Key password per alias (`android/key.password` as fallback) |
| `android/play-service-account.json` | Google Play service account |

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:android.bzl", "android_signing", "android_signing_config_from_secrets", "play_credentials_from_signing")

android_signing(name = "android", key_alias = "upload", secrets = "@app_secrets")
android_signing_config_from_secrets(name = "android_signing", signing = ":android")
play_credentials_from_signing(name = "play_credentials", signing = ":android")
```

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
examples/secret_store/ secret store conventions with fixture material
examples/full_stack/   every layer together: UniFFI, secrets, signing, packaging and stores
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
- Swift targets require an Apple C++ toolchain, which your project must
  provide and register.
- Android feature modules are not supported by the packaging rules; APK
  signing needs an `@androidsdk` toolchain exposing `apksigner`/`zipalign`.
- macOS packaging runs only on macOS hosts (system tools); DMG creation needs
  unsandboxed execution (`--strategy=MacosDmg=local`).
- The App Store capability check needs a team API key: individual keys cannot
  query provisioning endpoints, so the check is reported as a
  `compatibility_error` instead.

## License

[MIT](LICENSE)
