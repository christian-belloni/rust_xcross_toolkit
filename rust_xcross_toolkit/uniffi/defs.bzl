"""Public API for the UniFFI rules in rust_xcross_toolkit."""

load("//rust_xcross_toolkit/uniffi:android.bzl", _uniffi_android_library = "uniffi_android_library")
load("//rust_xcross_toolkit/uniffi:kotlin.bzl", _uniffi_kotlin_library = "uniffi_kotlin_library")
load("//rust_xcross_toolkit/uniffi:providers.bzl", _UniffiInfo = "UniffiInfo")
load("//rust_xcross_toolkit/uniffi:python.bzl", _uniffi_python_library = "uniffi_python_library")
load("//rust_xcross_toolkit/uniffi:swift.bzl", _uniffi_swift_library = "uniffi_swift_library")
load(
    "//rust_xcross_toolkit/uniffi:uniffi_library.bzl",
    _uniffi_bindgen = "uniffi_bindgen",
    _uniffi_library = "uniffi_library",
)

UniffiInfo = _UniffiInfo

uniffi_android_library = _uniffi_android_library

uniffi_bindgen = _uniffi_bindgen

uniffi_kotlin_library = _uniffi_kotlin_library

uniffi_library = _uniffi_library

uniffi_python_library = _uniffi_python_library

uniffi_swift_library = _uniffi_swift_library
