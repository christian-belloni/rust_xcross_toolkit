"""Android packaging adapters.

Wraps `android_binary` (APK) and `android_application` (AAB) outputs in
`AppPackageInfo`. Feature modules are not supported yet.
"""

load(
    "//rust_xcross_toolkit/packaging/private:android.bzl",
    _android_bundle = "android_bundle",
    _android_package = "android_package",
)

android_bundle = _android_bundle
android_package = _android_package
