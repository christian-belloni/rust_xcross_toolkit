"""Implementation of kotlin."""

load("@rules_kotlin//kotlin:jvm.bzl", "kt_jvm_library")
load("//rust_xcross_toolkit/uniffi/private:extract.bzl", "uniffi_files")

def uniffi_kotlin_library(
        name,
        library,
        deps = [],
        jna = "@uniffi_maven//:net_java_dev_jna_jna",
        coroutines = "@uniffi_maven//:org_jetbrains_kotlinx_kotlinx_coroutines_core_jvm",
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
        coroutines: Label of kotlinx-coroutines (needed by async bindings); set
            to None to omit it.
        **kwargs: Forwarded to `kt_jvm_library`.
    """
    uniffi_files(name = name + "_kotlin_srcs", library = library, kind = "kotlin_srcs")
    uniffi_files(name = name + "_native", library = library, kind = "shared_library")

    runtime_deps = [jna]
    if coroutines:
        runtime_deps.append(coroutines)

    kt_jvm_library(
        name = name,
        srcs = [name + "_kotlin_srcs"],
        data = [name + "_native"],
        deps = runtime_deps + deps,
        **kwargs
    )

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/uniffi:__pkg__",
])
