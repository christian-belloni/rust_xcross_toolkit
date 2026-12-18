# Windows packaging guide

MSIX packaging rules. They produce **unsigned** packages: the archives are
structurally valid (manifest, content types, block map) but not installable
until signed.

The packaging executables come from the `msix_toolchain`. This repository
registers it through `//toolchains/native:all` and `//toolchains/portable:all`;
downstream modules get it from those too, or force a variant:

```starlark
register_toolchains("@rust_xcross_toolkit//toolchains/native:all")
```

## `msix_bundle`

```starlark
load("//rust_xcross_toolkit/packaging:windows.bzl", "msix_bundle")

msix_bundle(
    name = "app_msix",
    assets = [
        "assets/Square150x150Logo.png",
        "assets/Square44x44Logo.png",
        "assets/StoreLogo.png",
    ],
    executable = "app.exe",
    identity_name = "com.example.app",
    payload = {":app": "app.exe"},
    publisher = "CN=Example",
    version = "1.0.0.0",
)
```

Returns `AppPackageInfo(platform = "windows", artifact = <name>.msix, metadata)`.

| Attribute | Purpose |
| :-- | :-- |
| `payload` | `label → path in package` map (a multi-file target maps under the destination directory) |
| `assets` | images placed under `Assets/`; `StoreLogo.png` is always required, the square logos are required when `executable` is set |
| `executable` | entry point; omit for framework/resource packages |
| `identity_name`, `publisher`, `publisher_display_name`, `version`, `architecture` | package identity |
| `display_name`, `description`, `background_color`, `app_list_entry` | shell metadata |
| `capabilities`, `restricted_capabilities`, `run_full_trust`, `entry_point` | capabilities and activation |
| `splash_screen_image`, `default_tile_wide_logo` | visual elements |
| `package_extensions`, `application_extensions` | raw XML escape hatch |
| `resources_languages` | `<Resources>` languages |
| `framework`, `resource_package` | package type flags |
| `package_dependencies` | `msix_dependency` targets |
| `target_device_families` | `msix_target_device` targets (default `Windows.Desktop`) |

## Helper rules

```starlark
load("//rust_xcross_toolkit/packaging:windows.bzl", "msix_dependency", "msix_target_device")

msix_dependency(
    name = "vclibs",
    min_version = "14.0.0.0",
    package_name = "Microsoft.VCLibs.140.00",
    publisher = "CN=Microsoft Corporation, ...",
)

msix_target_device(
    name = "desktop",
    min_version = "10.0.19041.0",
)
```

## `msixbundle`

Groups architecture-specific packages that share identity, publisher and
version:

```starlark
load("//rust_xcross_toolkit/packaging:windows.bzl", "msixbundle")

msixbundle(
    name = "app_bundle",
    packages = [":app_msix_x64", ":app_msix_arm64"],
)
```

## `appinstaller`

Generates the App Installer file used for sideloading and auto-updates:

```starlark
load("//rust_xcross_toolkit/packaging:windows.bzl", "appinstaller")

appinstaller(
    name = "app_installer",
    package = ":app_msix",
    package_uri = "https://example.com/app.msix",
    uri = "https://example.com/app.appinstaller",
)
```

## Signing

`sign_msix` signs a package (or bundle) with the signer from `msix_toolchain`.

```starlark
load("//rust_xcross_toolkit/signing:config.bzl", "signing_config")
load("//rust_xcross_toolkit/signing:windows.bzl", "sign_msix")

signing_config(
    name = "signing",
    certificate = "@signing_certificate//:certificate.pfx",
    password_env = "MSIX_CERT_PASSWORD",
    timestamp_url = "http://timestamp.digicert.com",
)

sign_msix(
    name = "app_signed",
    package = ":app_msix",
    signing = ":signing",
)
```

- The default toolchain uses the hermetic **jsign** signer (pure JVM).
- `//tools/msix_sign:signtool_signer` is an optional, non-hermetic signer for
  Windows. `//toolchains/native:msix` uses it but is exec-constrained to
  Windows, so the hermetic jsign signer stays the default elsewhere; register
  it explicitly (for example with `--extra_toolchains`) to prefer it on
  Windows too.
- The password is read from the environment variable named by `password_env`;
  pass it with `--action_env=MSIX_CERT_PASSWORD`. An empty `password_env` means
  an empty password (used by the committed test certificate).
- The certificate subject must match the package publisher.
- Certificates are injected by the `signing` module extension, which reads
  `$SIGNING_CERTIFICATE_PATH` (the legacy `$MSIX_CERTIFICATE_PATH` is still
  honored):

```starlark
signing = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/signing:extensions.bzl", "signing")
signing.certificate(name = "signing_certificate")
use_repo(signing, "signing_certificate")
```

Sign child packages before creating a bundle: the bundle manifest embeds their sizes.

## Current limitations

- No resource index (`PRI`) generation; assets are packaged as-is.
- The manifest element order follows the documented schema sequence; validate
  with a Windows validator if a package is rejected.
- `AppxBlockMap.xml` covers every part except itself; the bundle block map
  covers the bundle manifest only.
