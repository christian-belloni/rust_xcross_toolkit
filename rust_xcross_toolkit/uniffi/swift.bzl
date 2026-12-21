"""Swift adapters for UniFFI generated bindings."""

load(
    "//rust_xcross_toolkit/uniffi/private:swift.bzl",
    _uniffi_swift_library = "uniffi_swift_library",
)

uniffi_swift_library = _uniffi_swift_library
