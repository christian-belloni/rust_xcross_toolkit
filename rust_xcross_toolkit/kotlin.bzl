"""Kotlin adapters for UniFFI generated bindings."""

load("@rules_kotlin//kotlin:jvm.bzl", "kt_jvm_library")
load("//rust_xcross_toolkit/private:extract.bzl", "uniffi_field")

def uniffi_kotlin_library(
        name,
        library,
        deps = [],
        jna = "@uniffi_maven//:net_java_dev_jna_jna",
        **kwargs):
    """Builds a `kt_jvm_library` for the Kotlin bindings generated from `library`.

    The Kotlin bindings call the native library through JNA. The shared library
    is added to the target's runfiles; at runtime JNA must be able to find it,
    e.g. by setting `jna.library.path` to its runfiles directory.

    `library` must have been generated with a shared library, i.e. its
    `languages` must include a non-Swift language such as `kotlin`.

    Args:
        name: Name of the resulting `kt_jvm_library`.
        library: An `uniffi_library` target that generated Kotlin bindings.
        deps: Additional Kotlin/Java dependencies.
        jna: Label of the JNA artifact.
        **kwargs: Forwarded to `kt_jvm_library`.
    """
    uniffi_field(name = name + "_kotlin_srcs", library = library, field = "kotlin_srcs")
    uniffi_field(name = name + "_native", library = library, field = "shared_library")

    kt_jvm_library(
        name = name,
        srcs = [name + "_kotlin_srcs"],
        data = [name + "_native"],
        deps = [jna] + deps,
        **kwargs
    )
