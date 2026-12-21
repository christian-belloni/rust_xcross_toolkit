"""Apple packaging adapters.

`rules_apple` already builds, signs and archives the `.ipa`, and a
`macos_application` archive is a `.zip` of the signed `.app`; these rules
normalize the outputs into `AppPackageInfo`.

pkgbuild, productbuild and hdiutil are macOS only, so the macOS toolchain is
exec-constrained to macOS.
"""

load(
    "//rust_xcross_toolkit/packaging/private:apple.bzl",
    _ios_package = "ios_package",
    _macos_dmg = "macos_dmg",
    _macos_pkg = "macos_pkg",
)

ios_package = _ios_package
macos_dmg = _macos_dmg
macos_pkg = _macos_pkg
