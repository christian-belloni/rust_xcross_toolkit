"""Android adapters for UniFFI generated bindings."""

load(
    "//rust_xcross_toolkit/uniffi/private:android.bzl",
    _uniffi_android_library = "uniffi_android_library",
)

uniffi_android_library = _uniffi_android_library
