# Getting started

`rust_xcross_toolkit` connects a Rust core to native applications and carries
them through signing, packaging, notarization and store upload. This guide
walks the whole pipeline with the
[`full_stack` example](https://github.com/christian-belloni/rust_xcross_toolkit/tree/master/examples/full_stack),
which has one UniFFI library, four consumers and one target for every layer.

The generated reference pages hold the exact attributes; this page is the
narrative that tells you which page to open and in what order.

## What you'll build

```
UniFFI core ──► Swift app  ──► macOS .app ──► sign ──► .pkg/.dmg ──► notarize ──► App Store plan/status
             ├─► Swift app  ──► iOS .app   ──► IPA ─────────────────────────────► App Store plan/status
             ├─► Kotlin app ──► APK/AAB   ──► sign ───────────────────────────► Play plan/status
             └─► Python          Windows .exe ──► MSIX ──► sign ───────────────► Microsoft plan/status
secret store ──► apple_signing / android_signing ──► signing configs + store credentials
```

| Layer | Main rules | Reference |
| :-- | :-- | :-- |
| UniFFI bindings | `uniffi_library` and the language adapters | [uniffi_library.md](uniffi_library.md) |
| Secret store | `secrets.team`, `apple_signing`, `android_signing` | [secret_store.md](secret_store.md) |
| Packaging | `macos_pkg`, `ios_package`, `android_bundle`, `msix_bundle` | [packaging_apple.md](packaging_apple.md), [packaging_android.md](packaging_android.md), [packaging_windows.md](packaging_windows.md) |
| Signing | `signing_config`, `sign_macos`, `sign_android`, `sign_msix` | [signing_config.md](signing_config.md) |
| Notarization | `notarize` | [signing_apple.md](signing_apple.md) |
| Store | `*_upload`, `*_status` | [store_upload.md](store_upload.md), [store_status.md](store_status.md) |

## Prerequisites

- **Bazel 8.7 or newer** with bzlmod enabled (the default).
- A **Rust toolchain** registered through `rules_rs`; the toolkit needs it to
  build the Rust library and its helper tools.
- **macOS** for Apple packaging and notarization. Windows MSIX packaging is
  cross-platform, and the store plans are hermetic everywhere.
- The **Android SDK** (with its toolchains registered) for Android packaging.
- Real Apple, Google or Microsoft credentials only for notarization and
  publishing; every example in this guide runs without them.

Install the module with the version from the repository's home page:

```starlark
# MODULE.bazel
bazel_dep(name = "rust_xcross_toolkit", version = "2.0.2")

# Until the toolkit is on the Bazel Central Registry, fetch the release archive.
archive_override(
    module_name = "rust_xcross_toolkit",
    strip_prefix = "rust_xcross_toolkit-2.0.2",
    urls = ["https://github.com/christian-belloni/rust_xcross_toolkit/releases/download/v2.0.2/rust_xcross_toolkit-2.0.2.tar.gz"],
)

# rules_apple_codesign is not on the Bazel Central Registry either.
bazel_dep(name = "rules_apple_codesign", version = "2.0.0")

archive_override(
    module_name = "rules_apple_codesign",
    strip_prefix = "rules_apple_codesign-2.0.0",
    urls = ["https://github.com/christian-belloni/rules_apple_codesign/releases/download/v2.0.0/rules_apple_codesign-2.0.0.tar.gz"],
)
```

No toolchain registration is needed: the toolkit registers its UniFFI,
packaging and store toolchains. See [toolchains.md](toolchains.md) if you
want to override them.

## 1. One core, many consumers

Start with the Rust library and ask for every binding you need:

```starlark
load("//rust_xcross_toolkit/uniffi:defs.bzl", "uniffi_library")

uniffi_library(
    name = "hello",
    srcs = ["src/lib.rs"],
    # The uniffi proc-macros read Cargo.toml to derive package metadata.
    compile_data = ["Cargo.toml"],
    crate_name = "hello",
    languages = ["swift", "kotlin", "python"],
    deps = ["@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi"],
)
```

`uniffi_library` builds both a shared and a static Rust library and generates
the bindings for each requested language. Swift links the static library;
Kotlin, Android and Python load the shared one.

Each ecosystem then gets a thin adapter:

```starlark
uniffi_swift_library(name = "hello_swift", library = ":hello", module_name = "hello")
uniffi_kotlin_library(name = "hello_kotlin", library = ":hello")
uniffi_python_library(name = "hello_python", library = ":hello")
uniffi_android_library(name = "hello_android", library = ":hello")
```

A Swift target depends on `:hello_swift`, a Kotlin/JVM test on
`:hello_kotlin`, a Python test on `:hello_python`, and an Android library on
`:hello_android`. See [swift.md](swift.md), [kotlin.md](kotlin.md),
[android.md](android.md) and [python.md](python.md) for what each adapter
adds (module maps, JNA wiring, native library staging).

## 2. Secrets and signing material

Certificates, keystores and API keys should not be committed. In a real
project the `secrets` module extension fetches them from a secret store at
fetch time:

```starlark
secrets = use_extension(
    "@rust_xcross_toolkit//rust_xcross_toolkit/secret_store:extensions.bzl",
    "secrets",
)
secrets.team(name = "app_secrets", team = "my_team", all = True, prefix = "apple/")
use_repo(secrets, "app_secrets")
```

The fetched repository follows conventional names, so rules find material
without you listing every file:

```
apple/developer-id-application.p12     apple/developer-id-application.password
apple/developer-id-installer.p12       apple/developer-id-installer.password
apple/asc-key.p8
apple/profiles/<team-id>/<bundle-id>/app-store.mobileprovision
apple/profiles/<team-id>/<bundle-id>/mac-app-store.provisionprofile
android/keystore.jks                  android/keystore.password
android/keys/<alias>.password          android/play-service-account.json
```

The adapters turn that tree into typed signing material:

```starlark
apple_signing(
    name = "apple_material",
    bundle_id = "com.example.app",
    team_id = "TEAM1234",
    asc_key_id = "ABC123",
    secrets = "@app_secrets",
)

apple_signing_config(name = "app_signing", signing = ":apple_material")

android_signing(name = "android_material", key_alias = "upload", secrets = "@app_secrets")
android_signing_config_from_secrets(name = "android_signing", signing = ":android_material")
play_credentials_from_signing(name = "play_credentials", signing = ":android_material")
appstore_credentials_from_signing(name = "appstore_credentials", signing = ":apple_material")
```

The `secretctl` commands that populate and read this material can be run without
a global install through the prebuilt toolchain:
`bazel run @secretctl_toolchain//:secretctl -- <command>` (see
[secret_store.md](secret_store.md)).

If you already have a single certificate file, skip the secret-store adapters
and use `signing_config` directly (see step 4). The full conventions and the
CLI walkthrough are in [secret_store.md](secret_store.md),
[secret_store_apple.md](secret_store_apple.md),
[secret_store_android.md](secret_store_android.md) and
[credentials.md](credentials.md).

## 3. Package the app

Packaging rules turn native application targets into uploadable artifacts and
return `AppPackageInfo` (`artifact`, `metadata`, `platform`), which signing and
store rules consume.

```starlark
load("//rust_xcross_toolkit/packaging:apple.bzl", "ios_package", "macos_dmg", "macos_pkg")

macos_pkg(name = "macos_pkg", application = ":macos_app")
macos_dmg(name = "macos_dmg", application = ":macos_app", volume_name = "Hello")
ios_package(name = "ios_ipa", application = ":ios_app", dsyms = True)
```

```starlark
load("//rust_xcross_toolkit/packaging:android.bzl", "android_bundle", "android_package")

android_package(name = "apk_package", apk = ":android_apk")
android_bundle(name = "aab_package", application = ":android_aab")
```

```starlark
load("//rust_xcross_toolkit/packaging:windows.bzl", "msix_bundle")

msix_bundle(
    name = "hello_msix",
    assets = glob(["assets/*.png"]),
    executable = "hello.exe",
    identity_name = "com.example.app",
    payload = {":windows_app": "hello.exe"},
    publisher = "CN=Example",
)
```

The metadata a package carries (`artifact_kind`, `identity`, `version`,
entitlements, manifest) is what lets the store rules work without rebuilding
it. See [packaging_providers.md](packaging_providers.md) for the provider
shape.

## 4. Sign it

Signing is a separate rule so the same package can be signed for different
destinations. `signing_config` describes the certificate and how its password
is obtained:

```starlark
load("//rust_xcross_toolkit/signing:config.bzl", "signing_config")

signing_config(
    name = "app_signing",
    certificate = "signing/test.p12",
    # Prefer password_file/password_path over the environment.
    password_env = "MACOS_SIGNING_PASSWORD",
    timestamp_url = "none",
)
```

Then hand it to the platform signer or to the packaging rule:

```starlark
load("//rust_xcross_toolkit/signing:apple.bzl", "sign_macos")
load("//rust_xcross_toolkit/signing:android.bzl", "sign_android")
load("//rust_xcross_toolkit/signing:windows.bzl", "sign_msix")

sign_macos(name = "dmg_signed", package = ":macos_dmg", signing = ":app_signing")
sign_android(name = "aab_signed", package = ":aab_package", signing = ":android_signing")
sign_msix(name = "msix_signed", package = ":hello_msix", signing = ":msix_signing")
```

`:android_signing` comes from step 2; `:msix_signing` is another
`signing_config` over the MSIX certificate.

`macos_pkg` and `macos_dmg` also accept `application_signing` (re-sign the app
payload before packaging) and, for `macos_pkg`, `signing` for the installer.
The Apple signer always uses the portable `rcodesign` backend from
`rules_apple_codesign`; signing actions are `no-cache`/`no-remote`, and
passwords are read from a file or a named environment variable, never from
argv.

One practical limit: `productsign` requires a real Developer ID Installer
identity, so a throwaway code-signing certificate can sign the app payload but
not the installer. Use a real installer certificate for `macos_pkg(signing)`.

## 5. Notarize

Notarization submits a signed `.pkg` or `.dmg` to Apple and staples the ticket:

```starlark
load("//rust_xcross_toolkit/signing:apple.bzl", "notarize")

notarize(
    name = "dmg_notarized",
    package = ":dmg_signed",
    credentials = ":appstore_credentials",
    dry_run = True,   # copies the artifact; no network
)

notarize(
    name = "dmg_notarized_live",
    package = ":dmg_signed",
    credentials = ":appstore_credentials",
    tags = ["manual", "requires-network"],
)
```

The credentials are the same App Store Connect key used by store uploads. A
notarizing transition marks the artifact's dependency graph, so packaging and
signing can enable notarization-specific behavior (for example hardened
runtime) without knowing which rule consumes them. Live notarization needs
Apple credentials and network access, so keep it manual.

## 6. Upload and check status

Upload rules produce a hermetic, diffable JSON plan; they never contact a
store:

```starlark
load("//rust_xcross_toolkit/store:upload.bzl", "appstore_upload", "play_upload", "microsoft_store_upload")

appstore_upload(name = "appstore_plan", artifact = ":macos_pkg", credentials = ":appstore_credentials")
play_upload(name = "play_plan", artifact = ":aab_signed")
microsoft_store_upload(
    name = "windows_plan",
    artifact = ":msix_signed",
    credentials = ":windows_credentials",
    identity = "com.example.app",
    application_id = "app-1",
)
```

Status rules read the artifact's providers (the artifact is not built) and
write a JSON report:

```starlark
load("//rust_xcross_toolkit/store:status.bzl", "appstore_status", "microsoft_store_status", "play_status")

appstore_status(name = "appstore_status", artifact = ":macos_pkg")
play_status(name = "play_status", artifact = ":aab_package")
microsoft_store_status(name = "windows_status", artifact = ":msix_signed", application_id = "app-1")
```

Without credentials the report contains only metadata (store, identity,
application id); with credentials it queries the store at execution time.
Each status target also has a `_summary` companion binary that prints the
report. Publishing is a separate manual step through the `store_upload` tool.
See [store_upload.md](store_upload.md), [store_status.md](store_status.md) and
[store_credentials.md](store_credentials.md).

## 7. Run the example

The example lives in
[`examples/full_stack`](https://github.com/christian-belloni/rust_xcross_toolkit/tree/master/examples/full_stack)
and uses only throwaway fixture material.

Host tests (macOS; the MSIX and store parts run anywhere):

```sh
bazel test \
  //examples/full_stack:hello_python_test \
  //examples/full_stack:hello_kotlin_test \
  //examples/full_stack:hello_swift_test \
  //examples/full_stack:msix_test \
  //examples/full_stack:appstore_store_test \
  //examples/full_stack:windows_store_test \
  //examples/full_stack:macos_package_test
```

The macOS packaging chain is tagged `manual`; ask for it explicitly:

```sh
bazel build //examples/full_stack:macos_pkg //examples/full_stack:dmg_notarized
```

iOS needs an iOS platform:

```sh
bazel build //examples/full_stack:ios_ipa \
  --platforms=@build_bazel_apple_support//platforms:ios_sim_arm64
```

Android needs the Android platform flags:

```sh
bazel test //examples/full_stack:play_store_test --config=android_arm64
```

## Next steps

- [uniffi_library.md](uniffi_library.md) for every binding option.
- [secret_store.md](secret_store.md) for the server, the client and the
  repository conventions.
- [packaging_apple.md](packaging_apple.md),
  [packaging_android.md](packaging_android.md) and
  [packaging_windows.md](packaging_windows.md) for full packaging attributes.
- [signing_config.md](signing_config.md),
  [signing_apple.md](signing_apple.md),
  [signing_android.md](signing_android.md) and
  [signing_windows.md](signing_windows.md) for signing and notarization.
- [store_upload.md](store_upload.md) and [store_status.md](store_status.md)
  for the store plans and reports.
