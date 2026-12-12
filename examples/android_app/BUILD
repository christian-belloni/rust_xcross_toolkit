load("@rules_android//rules:rules.bzl", "android_binary")
load("@rules_kotlin//kotlin:android.bzl", "kt_android_library")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("//rust_xcross_toolkit:defs.bzl", "uniffi_android_library", "uniffi_library")

package(default_visibility = ["//visibility:public"])

# Build for an Android ABI, e.g.:
#   bazel build //examples/android_app:hello_world_apk \
#     --platforms=@rules_android//:arm64-v8a \
#     --android_platforms=@rules_android//:arm64-v8a
uniffi_library(
    name = "hello_world_rust",
    srcs = ["src/lib.rs"],
    # The uniffi proc-macros read Cargo.toml to derive package metadata.
    compile_data = ["Cargo.toml"],
    crate_name = "hello_world_android",
    languages = ["kotlin"],
    deps = ["@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi"],
)

uniffi_android_library(
    name = "hello_world_android",
    library = ":hello_world_rust",
)

kt_android_library(
    name = "app_lib",
    srcs = ["MainActivity.kt"],
    manifest = "AndroidManifest.xml",
    deps = [":hello_world_android"],
)

android_binary(
    name = "hello_world_apk",
    manifest = "AndroidManifest.xml",
    # Requires Android platform flags; not part of `bazel test //...`.
    tags = ["manual"],
    deps = [":app_lib"],
)

# Installs the APK on an emulator, verifies the activity text, then shuts the
# emulator down if this test started it. The APK ABI must match the system image
# selected below:
#   macOS arm64:  bazel test --config=android_arm64 ...
#   Linux x86_64: bazel test --config=android_x86_64 ...
sh_test(
    name = "hello_world_apk_emulator_test",
    srcs = ["run_on_emulator.sh"],
    data = [
        ":hello_world_apk.apk",
        "@androidsdk//:adb",
        "@androidsdk//:emulator",
        "@androidsdk//:emulator_runtime",
    ] + select({
        "@platforms//cpu:aarch64": ["@androidsdk//:emulator_images_android_35_arm64-v8a"],
        "@platforms//cpu:x86_64": ["@androidsdk//:emulator_images_android_35_x86_64"],
    }),
    env = select({
        "@platforms//cpu:aarch64": {
            "UNIFFI_ABI": "arm64-v8a",
            "UNIFFI_ADB": "$(rootpath @androidsdk//:adb)",
            "UNIFFI_APK": "$(rootpath :hello_world_apk.apk)",
            "UNIFFI_EMULATOR": "$(rootpath @androidsdk//:emulator)",
            "UNIFFI_SYSTEM_IMAGE_PATHS": "$(rootpaths @androidsdk//:emulator_images_android_35_arm64-v8a)",
        },
        "@platforms//cpu:x86_64": {
            "UNIFFI_ABI": "x86_64",
            "UNIFFI_ADB": "$(rootpath @androidsdk//:adb)",
            "UNIFFI_APK": "$(rootpath :hello_world_apk.apk)",
            "UNIFFI_EMULATOR": "$(rootpath @androidsdk//:emulator)",
            "UNIFFI_SYSTEM_IMAGE_PATHS": "$(rootpaths @androidsdk//:emulator_images_android_35_x86_64)",
        },
    }),
    env_inherit = [
        "ANDROID_HOME",
        "ANDROID_SDK_ROOT",
        "HOME",
    ],
    tags = [
        "exclusive",
        "local",
        "manual",
    ],
)
