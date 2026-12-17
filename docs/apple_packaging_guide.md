# Apple packaging guide

Packaging for iOS and macOS, plus notarization. The generated attribute
reference is in [apple_packaging.md](apple_packaging.md),
[apple_macos.md](apple_macos.md), [apple_notarization.md](apple_notarization.md)
and [apple_packaging_toolchain.md](apple_packaging_toolchain.md).

## Setup

Register the packaging toolchain from the **root** module:

```starlark
register_toolchains("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:default_macos_packaging")
```

The packaging executables (`pkgbuild`, `productbuild`, `hdiutil`, the
notarization wrapper) are resolved through `xcrun --find`, falling back to
system paths for OS tools, so packaging runs on a macOS host.

## Build flags

| Target | Flags |
| :-- | :-- |
| iOS simulator | `--platforms=@build_bazel_apple_support//platforms:ios_sim_arm64` |
| iOS UI test | the above plus `--ios_simulator_device="iPhone 17 Pro" --ios_simulator_version=26.2` |
| macOS | none; `--strategy=MacosDmg=local` for DMG targets (set by the `macos` config in `.bazelrc`) |

The host deployment target is forced to at least macOS 12.0 because Swift's
standard library requires it. Examples are tagged `manual`; run them
explicitly:

```sh
bazel test //examples/ios_app:ui_test \
  --platforms=@build_bazel_apple_support//platforms:ios_sim_arm64 \
  --ios_simulator_device="iPhone 17 Pro" --ios_simulator_version=26.2
bazel test //examples/macos_app:package_test
```

## iOS

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:packaging.bzl", "ios_package")

ios_package(
    name = "app_package",
    application = ":app",   # an ios_application
    dsyms = True,
)
```

The result is `AppPackageInfo(platform = "ios", artifact_kind = "ipa")`.

## macOS

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:macos.bzl", "macos_dmg", "macos_pkg")

macos_pkg(name = "app_pkg", application = ":app")

macos_dmg(
    name = "app_dmg",
    application = ":app",
    volume_name = "Hello",
)
```

- `macos_pkg` produces a signed installer package (`.pkg`);
  `macos_dmg` produces a disk image (`.dmg`). Both return `AppPackageInfo`.
- `macos_pkg` can sign the final product archive and re-sign the payload
  inside-out with `application_signing` (hardened runtime, timestamp,
  preserved entitlements), and can verify the result (`verify`).
- DMG creation mounts a temporary volume, which the sandbox forbids - hence
  the unsandboxed strategy for the `MacosDmg` action.

## Signing

Apple signing uses the shared `signing_config` from
`//rust_xcross_toolkit/deploy:signing.bzl` (certificate or keychain identity,
password from `password_env` or `password_path`):

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy:signing.bzl", "signing_config")

signing_config(
    name = "signing",
    identity = "Developer ID Installer: Example Corp (TEAMID1234)",
    keychain = "login.keychain-db",
)

macos_pkg(name = "app_pkg", application = ":app", signing = ":signing")
```

See [credentials.md](credentials.md) for the certificate sources.

## Notarization

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:notarization.bzl", "notarize")
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:credentials.bzl", "appstore_credentials")

# The same credentials target also works for appstore_upload.
appstore_credentials(
    name = "appstore_credentials",
    api_key = "//ci:AuthKey_ABC123.p8",
    key_id = "ABC123",
    issuer_id = "00000000-0000-0000-0000-000000000000",  # omit for individual keys
)

notarize(
    name = "pkg_notarized",
    package = ":app_pkg",
    credentials = ":appstore_credentials",
)
```

- `dry_run = True` copies the artifact instead of submitting it, so tests run
  without Apple credentials (see `examples/macos_app`).
- Submission, status polling and stapling are separate actions with distinct
  progress messages.
- `keychain_profile` selects credentials stored with
  `xcrun notarytool store-credentials` instead of an API key file.
