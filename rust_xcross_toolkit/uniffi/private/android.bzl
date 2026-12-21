"""Implementation of android."""

load("@rules_android//rules:rules.bzl", "android_library")
load("@rules_cc//cc:defs.bzl", "cc_import")
load("@rules_kotlin//kotlin:android.bzl", "kt_android_library")
load("//rust_xcross_toolkit/uniffi/private:extract.bzl", "uniffi_files")

def uniffi_android_library(
        name,
        library,
        deps = [],
        jna = "@uniffi_android_maven//:net_java_dev_jna_jna",
        **kwargs):
    """Builds a `kt_android_library` for the Kotlin bindings generated from `library`.

    The Kotlin bindings call the native library through JNA. The shared library
    is exposed through a `cc_import` and exported from an `android_library`, so
    it is packaged into the APK.

    `library` must have been generated with a shared library, i.e. its
    `languages` must include a non-Swift language such as `kotlin`, and the
    shared library must be built for Android.

    Args:
        name: Name of the resulting `kt_android_library`.
        library: An `uniffi_library` target that generated Kotlin bindings.
        deps: Additional Kotlin/Java dependencies.
        jna: Label of the JNA Android (AAR) artifact.
        **kwargs: Forwarded to `kt_android_library`.
    """
    uniffi_files(name = name + "_kotlin_srcs", library = library, kind = "kotlin_srcs")
    uniffi_files(name = name + "_native", library = library, kind = "shared_library")

    cc_import(
        name = name + "_ffi",
        shared_library = name + "_native",
    )

    android_library(
        name = name + "_native_lib",
        exports = [name + "_ffi"],
    )

    kt_android_library(
        name = name,
        srcs = [name + "_kotlin_srcs"],
        deps = [jna] + deps,
        exports = [name + "_native_lib"],
        **kwargs
    )

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/uniffi:__pkg__",
])
