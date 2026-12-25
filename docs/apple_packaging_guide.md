# Apple packaging guide

Packaging for iOS and macOS, plus notarization. The generated attribute
reference is in [packaging_apple.md](packaging_apple.md),
[signing_apple.md](signing_apple.md)
and [packaging_toolchain.md](packaging_toolchain.md).

## Setup

For remote execution, see [toolchains.md](toolchains.md#remote-execution).

The toolkit registers its packaging toolchains, so consumers normally register
nothing:

- `//toolchains/native` runs on macOS and uses the host Apple tools
  (`pkgbuild`, `productbuild`, `hdiutil`, `notarytool`).
- `//toolchains/portable` uses the prebuilt `pkg_pack`, `dmg_pack`,
  `notary` and `store_upload`, so it has no execution constraint and works on
  any host. `//toolchains/portable_source_built` builds those tools from
  source instead (used by this repository).

Register one explicitly from the **root** module to override them:

```starlark
register_toolchains("@rust_xcross_toolkit//toolchains/native:all")
# or
register_toolchains("@rust_xcross_toolkit//toolchains/portable:all")
# or
register_toolchains("@rust_xcross_toolkit//toolchains/portable_source_built:all")
```

Codesigning itself is always done by `rcodesign` through the
[rules_apple_codesign](https://github.com/christian-belloni/rules_apple_codesign)
module (there is no native Apple `codesign` backend); Apple's own `codesign`
is not used. Native packaging resolves its executables through
`xcrun --find`, falling back to system paths for OS tools, so it runs on a
macOS host.

## Build flags

| Target | Flags |
| :-- | :-- |
| iOS simulator | `--platforms=<your ios_sim platform>` |
| iOS UI test | the above plus `--ios_simulator_device="iPhone 17 Pro" --ios_simulator_version=26.2` |
| macOS | none; `--strategy=MacosDmg=local` for DMG targets (set by the `macos` config in `.bazelrc`) |

The host deployment target is forced to at least macOS 12.0 because Swift's
standard library requires it. Examples are tagged `manual`; run them
explicitly:

```sh
bazel test //examples/ios_app:ui_test \
  --platforms=<your ios_sim platform> \
  --ios_simulator_device="iPhone 17 Pro" --ios_simulator_version=26.2
bazel test //examples/macos_app:package_test
```

## iOS

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:apple.bzl", "ios_package")

ios_package(
    name = "app_package",
    application = ":app",   # an ios_application
    dsyms = True,
)
```

The result is `AppPackageInfo(platform = "ios", artifact_kind = "ipa")`.

## macOS

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:apple.bzl", "macos_dmg", "macos_pkg")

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
- `macos_dmg` accepts the same `application_signing` credentials to re-sign
  the payload before the disk image is assembled.
- Payload signing, product signing and verification each run as their own
  action through the toolchain's `codesign` wrapper.
- DMG creation mounts a temporary volume, which the sandbox forbids - hence
  the unsandboxed strategy for the `MacosDmg` action.

## Signing

Apple signing uses the shared `signing_config` from
`//rust_xcross_toolkit/signing:config.bzl` (a PKCS#12 certificate and its
password from `password_env`, `password_file` or `password_path`):

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:config.bzl", "signing_config")

signing_config(
    name = "signing",
    certificate = "signing/developer-id-installer.p12",
    password_path = "signing/password",
)

macos_pkg(name = "app_pkg", application = ":app", signing = ":signing")
```

`sign_macos` (from `//rust_xcross_toolkit/signing:apple.bzl`) signs any
packaged artifact through the same wrapper:

```starlark
sign_macos(name = "pkg_signed", package = ":app_pkg", signing = ":signing")
```

Signing always uses the `rcodesign` backend, so it needs a certificate file
(`.p12`) and its password: use `certificate` + `password_path` (or
`password_env`). The `identity` and `keychain` attributes are no longer used.
When timestamping is enabled, rcodesign signs in its notarization mode
(hardened runtime on every nested binary, Developer ID certificate required);
`timestamp_url = "none"` keeps signing hermetic for tests and still enables
the hardened runtime.

See [credentials.md](credentials.md) for the certificate sources.

## Notarization

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:apple.bzl", "notarize")
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:credentials.bzl", "appstore_credentials")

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
- On the portable toolchain the notarization steps use `notary` (Apple's
  Notary API) and `rcodesign` for stapling instead of `notarytool`: pass the
  App Store Connect key file (`--key`) and key id, plus the issuer for team
  keys (individual keys omit it). `keychain_profile` needs the native backend.
- `notarize` marks the artifact's dependency graph with the
  `//rust_xcross_toolkit/signing:notarizing` build setting, so packaging and
  signing rules can prepare it for notarization (e.g. rcodesign's hardening
  mode). It can also be forced with
  `--//rust_xcross_toolkit/signing:notarizing`.
- Before submitting (unless `dry_run`), the artifact is checked with the
  toolchain's codesign wrapper at the `notarization` level, so obvious
  problems (missing Developer ID certificate, timestamp or hardened runtime)
  fail locally with a precise error instead of an Apple rejection.
- Submission, status polling and stapling are separate actions with distinct
  progress messages.
- `keychain_profile` selects credentials stored with
  `xcrun notarytool store-credentials` instead of an API key file.
