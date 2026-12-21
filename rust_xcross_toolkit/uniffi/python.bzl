"""Python adapters for UniFFI generated bindings."""

load(
    "//rust_xcross_toolkit/uniffi/private:python.bzl",
    _uniffi_python_library = "uniffi_python_library",
)

uniffi_python_library = _uniffi_python_library
