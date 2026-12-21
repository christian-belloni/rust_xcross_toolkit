"""The core `uniffi_bindgen` rule and the `uniffi_library` macro."""

load(
    "//rust_xcross_toolkit/uniffi/private:uniffi_library.bzl",
    _uniffi_bindgen = "uniffi_bindgen",
    _uniffi_library = "uniffi_library",
)

uniffi_bindgen = _uniffi_bindgen
uniffi_library = _uniffi_library
