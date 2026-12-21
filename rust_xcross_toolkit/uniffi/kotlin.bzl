"""Kotlin adapters for UniFFI generated bindings."""

load(
    "//rust_xcross_toolkit/uniffi/private:kotlin.bzl",
    _uniffi_kotlin_library = "uniffi_kotlin_library",
)

uniffi_kotlin_library = _uniffi_kotlin_library
