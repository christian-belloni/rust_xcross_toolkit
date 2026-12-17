"""Loading phase tests: every public .bzl must load from a downstream module.

Loading a file here runs its load statements in the e2e module's repo mapping,
which is exactly where a missing hard dependency of the toolkit shows up.
"""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:android.bzl", "uniffi_android_library")
load(
    "@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:defs.bzl",
    _defs_android = "uniffi_android_library",
    _defs_kotlin = "uniffi_kotlin_library",
    _defs_library = "uniffi_library",
    _defs_python = "uniffi_python_library",
    _defs_swift = "uniffi_swift_library",
)
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:extensions.bzl", "uniffi")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:kotlin.bzl", "uniffi_kotlin_library")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi/private:config.bzl", "toml_quote")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi/private:crate_names.bzl", "CrateNamesInfo")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi/private:extract.bzl", "uniffi_files")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi/private:generate.bzl", "library_from_target")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:providers.bzl", "UniffiInfo")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:python.bzl", "uniffi_python_library")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:swift.bzl", "uniffi_swift_library")
load("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:uniffi_library.bzl", "uniffi_library")
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:android.bzl", "android_bundle", "android_package")
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:apple.bzl", "ios_package", "macos_dmg", "macos_pkg")
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:providers.bzl", "AppMetadataInfo", "AppPackageInfo")
load("@rust_xcross_toolkit//rust_xcross_toolkit/packaging:windows.bzl", "appinstaller", "msix_bundle", "msixbundle")
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:android.bzl", "android_signing_config", "sign_android")
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:apple.bzl", "notarize")
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:config.bzl", "signing_config")
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:extensions.bzl", "signing")
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")
load("@rust_xcross_toolkit//rust_xcross_toolkit/signing:windows.bzl", "sign_msix")
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:credentials.bzl", "appstore_credentials", "microsoft_store_credentials", "play_credentials", "store_credentials")
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:providers.bzl", "StoreCredentialsInfo", "StoreUploadInfo")
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:status.bzl", "appstore_status", "microsoft_store_status", "play_status", "store_status")
load("@rust_xcross_toolkit//rust_xcross_toolkit/store:upload.bzl", "appstore_upload", "microsoft_store_upload", "play_upload", "store_upload")
load("@rust_xcross_toolkit//toolchains:packaging_toolchain.bzl", "declare_android_packaging_toolchain", "declare_macos_packaging_toolchain", "declare_msix_toolchain")
load("@rust_xcross_toolkit//toolchains:store_toolchain.bzl", "declare_store_upload_toolchain")
load("@rust_xcross_toolkit//toolchains:uniffi_toolchain.bzl", "declare_uniffi_toolchain", "uniffi_toolchain")

def loading_tests(name):
    env = loadingtest.make(name)

    # macros and functions
    for case, macro in [
        ("android_bundle", android_bundle),
        ("android_package", android_package),
        ("android_signing_config", android_signing_config),
        ("appinstaller", appinstaller),
        ("appstore_credentials", appstore_credentials),
        ("appstore_status", appstore_status),
        ("appstore_upload", appstore_upload),
        ("declare_android_packaging_toolchain", declare_android_packaging_toolchain),
        ("declare_macos_packaging_toolchain", declare_macos_packaging_toolchain),
        ("declare_msix_toolchain", declare_msix_toolchain),
        ("declare_store_upload_toolchain", declare_store_upload_toolchain),
        ("declare_uniffi_toolchain", declare_uniffi_toolchain),
        ("ios_package", ios_package),
        ("library_from_target", library_from_target),
        ("macos_dmg", macos_dmg),
        ("macos_pkg", macos_pkg),
        ("microsoft_store_credentials", microsoft_store_credentials),
        ("microsoft_store_status", microsoft_store_status),
        ("microsoft_store_upload", microsoft_store_upload),
        ("msix_bundle", msix_bundle),
        ("msixbundle", msixbundle),
        ("notarize", notarize),
        ("play_credentials", play_credentials),
        ("play_status", play_status),
        ("play_upload", play_upload),
        ("sign_android", sign_android),
        ("sign_msix", sign_msix),
        ("signing_config", signing_config),
        ("store_credentials", store_credentials),
        ("store_status", store_status),
        ("store_upload", store_upload),
        ("toml_quote", toml_quote),
        ("uniffi_android_library", uniffi_android_library),
        ("uniffi_files", uniffi_files),
        ("uniffi_kotlin_library", uniffi_kotlin_library),
        ("uniffi_library", uniffi_library),
        ("uniffi_python_library", uniffi_python_library),
        ("uniffi_swift_library", uniffi_swift_library),
    ]:
        loadingtest.equals(env, case, True, type(macro) in ["function", "rule"])

    # defs.bzl re-exports the adapters
    loadingtest.equals(env, "defs_android", uniffi_android_library, _defs_android)
    loadingtest.equals(env, "defs_kotlin", uniffi_kotlin_library, _defs_kotlin)
    loadingtest.equals(env, "defs_library", uniffi_library, _defs_library)
    loadingtest.equals(env, "defs_python", uniffi_python_library, _defs_python)
    loadingtest.equals(env, "defs_swift", uniffi_swift_library, _defs_swift)

    # providers
    for case, provider in [
        ("AppMetadataInfo", AppMetadataInfo),
        ("AppPackageInfo", AppPackageInfo),
        ("CrateNamesInfo", CrateNamesInfo),
        ("SigningInfo", SigningInfo),
        ("StoreCredentialsInfo", StoreCredentialsInfo),
        ("StoreUploadInfo", StoreUploadInfo),
        ("UniffiInfo", UniffiInfo),
    ]:
        loadingtest.equals(env, case, "Provider", type(provider))
