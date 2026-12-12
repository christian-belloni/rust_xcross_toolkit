# Windows packaging

MSIX packaging rules. They produce **unsigned** packages: the archives are
structurally valid (manifest, content types, block map) but not installable
until signed.

The packaging executables come from the `msix_toolchain`. This repository
registers `//rust_xcross_toolkit/deploy/windows:default_msix`; downstream modules must register it
too:

```starlark
register_toolchains("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/windows:default_msix")
```

## `msix_bundle`

```starlark
load("//rust_xcross_toolkit/deploy/windows:msix.bzl", "msix_bundle")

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
load("//rust_xcross_toolkit/deploy/windows:msix.bzl", "msix_dependency", "msix_target_device")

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
load("//rust_xcross_toolkit/deploy/windows:msixbundle.bzl", "msixbundle")

msixbundle(
    name = "app_bundle",
    packages = [":app_msix_x64", ":app_msix_arm64"],
)
```

## `appinstaller`

Generates the App Installer file used for sideloading and auto-updates:

```starlark
load("//rust_xcross_toolkit/deploy/windows:appinstaller.bzl", "appinstaller")

appinstaller(
    name = "app_installer",
    package = ":app_msix",
    package_uri = "https://example.com/app.msix",
    uri = "https://example.com/app.appinstaller",
)
```

## Current limitations

- Unsigned packages only (no `AppxSignature.p7x`).
- No resource index (`PRI`) generation; assets are packaged as-is.
- The manifest element order for `Framework`, `ResourcePackage` and
  `Extensions` should be re-checked against a Windows validator when signing is
  added.
- `AppxBlockMap.xml` covers every part except itself; the bundle block map
  covers the bundle manifest only.
