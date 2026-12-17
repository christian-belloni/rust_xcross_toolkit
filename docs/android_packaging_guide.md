# Android packaging guide

How to go from `android_binary` / `android_application` outputs to signed
artifacts and store plans. The generated attribute reference is in
[android_packaging.md](android_packaging.md), [android_signing.md](android_signing.md)
and [android_packaging_toolchain.md](android_packaging_toolchain.md).

## Setup

Register the packaging toolchain from the **root** module:

```starlark
register_toolchains("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:default_android_packaging")
```

`default_android_packaging` carries the AAB signer but no APK tools; to sign
APKs it needs `apksigner` and `zipalign` from your Android SDK. Declare your own
toolchain with those set (this repository's examples use
`sdk_android_packaging`, backed by a hermetic SDK):

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:toolchain.bzl", "declare_android_packaging_toolchain")

declare_android_packaging_toolchain(
    name = "my_android_packaging",
    apksigner = "@androidsdk//:apksigner",
    zipalign = "@androidsdk//:zipalign",
)
```

## Build flags

Android packaging is a cross-build: pass the platform flags or the native
library is built for the host.

| Host | Flags |
| :-- | :-- |
| Apple Silicon | `--config=android_arm64` |
| Linux / Intel | `--config=android_x86_64` |

These configs set `--android_platforms`; when the Rust library is linked into
the APK you may also need `--platforms=@rules_android//:arm64-v8a` (or the x86_64
equivalent) - see the comment at the top of `examples/android_app/BUILD`.

Examples are tagged `manual`; build them explicitly:

```sh
bazel build --config=android_arm64 //examples/android_app:hello_aab_package
```

## Packaging

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:packaging.bzl", "android_bundle", "android_package")

android_package(name = "app_apk", apk = ":app_binary")

android_bundle(
    name = "app_aab",
    application = ":app_application",
    deploy_script = True,
)
```

- `android_package` wraps a `.apk` (from `android_binary`) in
  `AppPackageInfo(platform = "android", artifact_kind = "apk")`.
- `android_bundle` wraps the unsigned AAB from `android_application` in
  `AppPackageInfo(..., artifact_kind = "aab")`. With `deploy_script = True` the
  generated deploy script is exposed in the `deploy_script` output group
  (`filegroup(output_group = "deploy_script")`).
- Feature modules are not supported yet.

## Signing

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/android:signing.bzl", "android_signing_config", "sign_android")

android_signing_config(
    name = "android_signing",
    keystore = "//ci:upload.keystore",
    key_alias = "upload",
    password_env = "ANDROID_KEYSTORE_PASSWORD",
    key_password_env = "ANDROID_KEY_PASSWORD",
)

sign_android(name = "app_aab_signed", package = ":app_aab", signing = ":android_signing")
```

- APKs are zipaligned and signed with `apksigner`; AABs with the JDK signer
  (`tools/android_sign`).
- Passwords come from `password_env` (default `ANDROID_KEYSTORE_PASSWORD`) and
  `key_password_env`, from password files (`password_file` /
  `key_password_file`, which are action inputs), or from execution-time paths
  (`password_path` / `key_password_path`, never action inputs - preferred).
- The key password defaults to the store password.
- Signing actions are `no-cache`/`no-remote`; keystores never reach a cache.
- See [credentials.md](credentials.md) for obtaining an upload key and
  Play App Signing.

## Store plans and status

```starlark
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:credentials.bzl", "play_credentials")
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:upload.bzl", "play_upload")
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/store:status.bzl", "play_status")

play_credentials(
    name = "play_credentials",
    service_account = ":service-account.json",
)

play_upload(
    name = "play_plan",
    artifact = ":app_aab_signed",
    credentials = ":play_credentials",
    settings = {"package_name": "com.example.app"},
)

play_status(name = "play_status", artifact = ":app_aab_signed", credentials = ":play_credentials")
```

`play_upload` produces a hermetic JSON plan; publishing is a separate,
non-hermetic step (see [store_upload.md](store_upload.md)). `play_status` and
its `<name>_summary` companion are described in [store_status.md](store_status.md).
