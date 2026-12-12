"""Providers exposed by rust_xcross_toolkit."""

UniffiInfo = provider(
    doc = "Information about UniFFI bindings generated from a Rust library.",
    fields = {
        "crate_name": "The Rust crate name the bindings were generated for.",
        "crate_names": "Sorted list of every UniFFI crate in the library.",
        "crate_root_files": "Depset of files staged into crate root directories, transitively.",
        "crate_roots": "Depset of (crate name, execroot-relative root path) tuples, transitively.",
        "ffi_header": "Depset with the generated C FFI header (Swift), if any.",
        "ffi_modulemap": "Depset with the generated C FFI modulemap (Swift), if any.",
        "kotlin_srcs": "Depset of generated Kotlin sources.",
        "python_srcs": "Depset of generated Python sources.",
        "ruby_srcs": "Depset of generated Ruby sources.",
        "shared_library": "Depset with the compiled shared library, if any.",
        "static_library": "Depset with the compiled static library, if any.",
        "swift_srcs": "Depset of generated Swift sources.",
    },
)
