load("@bazel_skylib//:bzl_library.bzl", "bzl_library")
load("@stardoc//stardoc:stardoc.bzl", "stardoc")

# --- Our libraries ----------------------------------------------------------

bzl_library(
    name = "providers",
    srcs = ["//rust_xcross_toolkit:providers.bzl"],
)

bzl_library(
    name = "toolchain",
    srcs = ["//toolchains:toolchain.bzl"],
)

bzl_library(
    name = "extract",
    srcs = ["//rust_xcross_toolkit/private:extract.bzl"],
    deps = [":providers"],
)

bzl_library(
    name = "generate",
    srcs = ["//rust_xcross_toolkit/private:generate.bzl"],
    deps = [":toolchain"],
)

bzl_library(
    name = "config",
    srcs = ["//rust_xcross_toolkit/private:config.bzl"],
    deps = ["@bazel_lib//lib:copy_file"],
)

bzl_library(
    name = "rules_rust_providers",
    srcs = ["@rules_rust//rust/private:providers.bzl"],
)

bzl_library(
    name = "crate_names",
    srcs = ["//rust_xcross_toolkit/private:crate_names.bzl"],
    deps = [":rules_rust_providers"],
)

bzl_library(
    name = "uniffi_library",
    srcs = ["//rust_xcross_toolkit:uniffi_library.bzl"],
    deps = [
        ":config",
        ":crate_names",
        ":extract",
        ":generate",
        ":providers",
        ":toolchain",
        "@bazel_lib//lib:copy_file",
        "@rules_rs//rs:rust_shared_library",
        "@rules_rs//rs:rust_static_library",
    ],
)

bzl_library(
    name = "swift",
    srcs = ["//rust_xcross_toolkit:swift.bzl"],
    deps = [
        ":extract",
        ":providers",
        "@bazel_lib//lib:copy_file",
        "@rules_cc//cc:defs",
        "@rules_swift//swift",
    ],
)

bzl_library(
    name = "python",
    srcs = ["//rust_xcross_toolkit:python.bzl"],
    deps = [
        ":providers",
        "@bazel_lib//lib:copy_file",
        "@rules_python//python:defs",
    ],
)

# --- Deployment rules -------------------------------------------------------

bzl_library(
    name = "deploy_providers",
    srcs = ["//rust_xcross_toolkit/deploy:providers.bzl"],
)

bzl_library(
    name = "deploy_signing_config",
    srcs = ["//rust_xcross_toolkit/deploy:signing.bzl"],
    deps = [
        ":deploy_providers",
        "@bazel_skylib//rules:common_settings",
    ],
)

bzl_library(
    name = "deploy_msix_toolchain",
    srcs = ["//rust_xcross_toolkit/deploy/windows:toolchain.bzl"],
)

bzl_library(
    name = "deploy_msix",
    srcs = ["//rust_xcross_toolkit/deploy/windows:msix.bzl"],
    deps = [
        ":deploy_msix_toolchain",
        ":deploy_providers",
    ],
)

bzl_library(
    name = "deploy_msixbundle",
    srcs = ["//rust_xcross_toolkit/deploy/windows:msixbundle.bzl"],
    deps = [
        ":deploy_msix_toolchain",
        ":deploy_providers",
    ],
)

bzl_library(
    name = "deploy_appinstaller",
    srcs = ["//rust_xcross_toolkit/deploy/windows:appinstaller.bzl"],
    deps = [":deploy_providers"],
)

bzl_library(
    name = "deploy_signing",
    srcs = ["//rust_xcross_toolkit/deploy/windows:signing.bzl"],
    deps = [
        ":deploy_msix_toolchain",
        ":deploy_providers",
    ],
)

bzl_library(
    name = "android_packaging_toolchain",
    srcs = ["//rust_xcross_toolkit/deploy/android:toolchain.bzl"],
)

bzl_library(
    name = "android_packaging",
    srcs = ["//rust_xcross_toolkit/deploy/android:packaging.bzl"],
    deps = [
        ":deploy_providers",
        "@rules_android//providers:providers_bzl",
    ],
)

bzl_library(
    name = "android_signing",
    srcs = ["//rust_xcross_toolkit/deploy/android:signing.bzl"],
    deps = [
        ":android_packaging_toolchain",
        ":deploy_providers",
    ],
)

bzl_library(
    name = "apple_packaging_toolchain",
    srcs = ["//rust_xcross_toolkit/deploy/apple:toolchain.bzl"],
)

bzl_library(
    name = "apple_packaging",
    srcs = ["//rust_xcross_toolkit/deploy/apple:packaging.bzl"],
    deps = [
        ":deploy_providers",
        "@rules_apple//apple:providers",
    ],
)

bzl_library(
    name = "apple_macos",
    srcs = ["//rust_xcross_toolkit/deploy/apple:macos.bzl"],
    deps = [
        ":apple_packaging_toolchain",
        ":deploy_providers",
        "@rules_apple//apple:providers",
    ],
)

bzl_library(
    name = "apple_notarization",
    srcs = ["//rust_xcross_toolkit/deploy/apple:notarization.bzl"],
    deps = [
        ":apple_packaging_toolchain",
        ":deploy_providers",
    ],
)

bzl_library(
    name = "store_providers",
    srcs = ["//rust_xcross_toolkit/deploy/store:providers.bzl"],
)

bzl_library(
    name = "store_toolchain",
    srcs = ["//rust_xcross_toolkit/deploy/store:toolchain.bzl"],
)

bzl_library(
    name = "store_credentials",
    srcs = ["//rust_xcross_toolkit/deploy/store:credentials.bzl"],
    deps = [":deploy_providers"],
)

bzl_library(
    name = "store_upload",
    srcs = ["//rust_xcross_toolkit/deploy/store:upload.bzl"],
    deps = [
        ":deploy_providers",
        ":store_providers",
        ":store_toolchain",
    ],
)

# --- Generated docs ---------------------------------------------------------

stardoc(
    name = "providers_doc",
    out = "providers.md",
    input = "//rust_xcross_toolkit:providers.bzl",
    deps = [":providers"],
)

stardoc(
    name = "uniffi_library_doc",
    out = "uniffi_library.md",
    input = "//rust_xcross_toolkit:uniffi_library.bzl",
    deps = [":uniffi_library"],
)

stardoc(
    name = "swift_doc",
    out = "swift.md",
    input = "//rust_xcross_toolkit:swift.bzl",
    deps = [":swift"],
)

stardoc(
    name = "python_doc",
    out = "python.md",
    input = "//rust_xcross_toolkit:python.bzl",
    deps = [":python"],
)

stardoc(
    name = "toolchain_doc",
    out = "toolchain.md",
    input = "//toolchains:toolchain.bzl",
    deps = [":toolchain"],
)

stardoc(
    name = "deploy_providers_doc",
    out = "deploy_providers.md",
    input = "//rust_xcross_toolkit/deploy:providers.bzl",
    deps = [":deploy_providers"],
)

stardoc(
    name = "deploy_signing_config_doc",
    out = "deploy_signing_config.md",
    input = "//rust_xcross_toolkit/deploy:signing.bzl",
    deps = [":deploy_signing_config"],
)

stardoc(
    name = "deploy_msix_toolchain_doc",
    out = "deploy_msix_toolchain.md",
    input = "//rust_xcross_toolkit/deploy/windows:toolchain.bzl",
    deps = [":deploy_msix_toolchain"],
)

stardoc(
    name = "deploy_msix_doc",
    out = "deploy_msix.md",
    input = "//rust_xcross_toolkit/deploy/windows:msix.bzl",
    deps = [":deploy_msix"],
)

stardoc(
    name = "deploy_msixbundle_doc",
    out = "deploy_msixbundle.md",
    input = "//rust_xcross_toolkit/deploy/windows:msixbundle.bzl",
    deps = [":deploy_msixbundle"],
)

stardoc(
    name = "deploy_appinstaller_doc",
    out = "deploy_appinstaller.md",
    input = "//rust_xcross_toolkit/deploy/windows:appinstaller.bzl",
    deps = [":deploy_appinstaller"],
)

stardoc(
    name = "deploy_signing_doc",
    out = "deploy_signing.md",
    input = "//rust_xcross_toolkit/deploy/windows:signing.bzl",
    deps = [":deploy_signing"],
)

stardoc(
    name = "android_packaging_doc",
    out = "android_packaging.md",
    input = "//rust_xcross_toolkit/deploy/android:packaging.bzl",
    deps = [":android_packaging"],
)

stardoc(
    name = "android_signing_doc",
    out = "android_signing.md",
    input = "//rust_xcross_toolkit/deploy/android:signing.bzl",
    deps = [":android_signing"],
)

stardoc(
    name = "android_packaging_toolchain_doc",
    out = "android_packaging_toolchain.md",
    input = "//rust_xcross_toolkit/deploy/android:toolchain.bzl",
    deps = [":android_packaging_toolchain"],
)

stardoc(
    name = "apple_packaging_doc",
    out = "apple_packaging.md",
    input = "//rust_xcross_toolkit/deploy/apple:packaging.bzl",
    deps = [":apple_packaging"],
)

stardoc(
    name = "apple_macos_doc",
    out = "apple_macos.md",
    input = "//rust_xcross_toolkit/deploy/apple:macos.bzl",
    deps = [":apple_macos"],
)

stardoc(
    name = "apple_packaging_toolchain_doc",
    out = "apple_packaging_toolchain.md",
    input = "//rust_xcross_toolkit/deploy/apple:toolchain.bzl",
    deps = [":apple_packaging_toolchain"],
)

stardoc(
    name = "apple_notarization_doc",
    out = "apple_notarization.md",
    input = "//rust_xcross_toolkit/deploy/apple:notarization.bzl",
    deps = [":apple_notarization"],
)

stardoc(
    name = "store_providers_doc",
    out = "store_providers.md",
    input = "//rust_xcross_toolkit/deploy/store:providers.bzl",
    deps = [":store_providers"],
)

stardoc(
    name = "store_toolchain_doc",
    out = "store_toolchain.md",
    input = "//rust_xcross_toolkit/deploy/store:toolchain.bzl",
    deps = [":store_toolchain"],
)

stardoc(
    name = "store_credentials_doc",
    out = "store_credentials.md",
    input = "//rust_xcross_toolkit/deploy/store:credentials.bzl",
    deps = [":store_credentials"],
)

stardoc(
    name = "store_upload_doc",
    out = "store_upload.md",
    input = "//rust_xcross_toolkit/deploy/store:upload.bzl",
    deps = [":store_upload"],
)
