"""Swift adapters for UniFFI generated bindings."""

load("@rules_cc//cc:defs.bzl", "cc_import")
load("@rules_swift//swift:swift.bzl", "swift_interop_hint", "swift_library")
load("//rust_xcross_toolkit/private:extract.bzl", "uniffi_field")

def uniffi_swift_library(name, library, module_name, deps = [], **kwargs):
    """Builds a `swift_library` for the Swift bindings generated from `library`.

    The generated C FFI module (header + modulemap + static library) is wired in
    as well, so the resulting target is ready to use from an application.

    Args:
        name: Name of the resulting `swift_library`.
        library: An `uniffi_library` target that generated Swift bindings.
        module_name: Swift module name; must match the UniFFI module name.
        deps: Additional Swift dependencies.
        **kwargs: Forwarded to `swift_library`.
    """
    uniffi_field(name = name + "_swift_srcs", library = library, field = "swift_srcs")
    uniffi_field(name = name + "_header", library = library, field = "ffi_header")
    uniffi_field(name = name + "_modulemap", library = library, field = "ffi_modulemap")
    uniffi_field(name = name + "_static", library = library, field = "static_library")

    swift_interop_hint(
        name = name + "_interop",
        module_map = name + "_modulemap",
        module_name = module_name + "FFI",
    )

    cc_import(
        name = name + "_ffi",
        alwayslink = True,
        aspect_hints = [name + "_interop"],
        hdrs = [name + "_header"],
        static_library = name + "_static",
    )

    swift_library(
        name = name,
        srcs = [name + "_swift_srcs"],
        module_name = module_name,
        deps = [name + "_ffi"] + deps,
        **kwargs
    )
