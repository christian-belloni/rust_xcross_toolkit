load("@rules_android//rules:rules.bzl", "android_application", "android_binary")
load("@rules_kotlin//kotlin:android.bzl", "kt_android_library")
load("@rules_python//python:defs.bzl", "py_test")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("//rust_xcross_toolkit:defs.bzl", "uniffi_android_library", "uniffi_library")
load("//rust_xcross_toolkit/deploy/android:packaging.bzl", "android_bundle", "android_package")
load("//rust_xcross_toolkit/deploy/android:signing.bzl", "android_signing_config", "sign_android")
load("//rust_xcross_toolkit/deploy/store:credentials.bzl", "play_credentials")
load("//rust_xcross_toolkit/deploy/store:status.bzl", "play_status")
load("//rust_xcross_toolkit/deploy/store:upload.bzl", "play_upload")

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

android_application(
    name = "hello_aab",
    bundle_config_file = "bundle_config.pb.json",
    manifest = "AndroidManifest.xml",
    manifest_values = {
        "applicationId": "com.example.helloworld",
        "versionCode": "1",
        "versionName": "1.0",
    },
    # Requires Android platform flags; not part of `bazel test //...`.
    tags = ["manual"],
    deps = [":app_lib"],
)

android_package(
    name = "hello_apk_package",
    apk = ":hello_world_apk",
    tags = ["manual"],
)

android_bundle(
    name = "hello_aab_package",
    application = ":hello_aab",
    deploy_script = True,
    tags = ["manual"],
)

filegroup(
    name = "hello_aab_deploy_script",
    srcs = [":hello_aab_package"],
    output_group = "deploy_script",
    tags = ["manual"],
)

android_signing_config(
    name = "android_signing",
    key_alias = "upload",
    keystore = "signing/test.keystore",
)

# Long aliases used to fail in the JDK JarSigner ("Name too long").
android_signing_config(
    name = "android_signing_long_alias",
    key_alias = "my-very-long-upload-alias",
    keystore = "signing/test.keystore",
)

android_signing_config(
    name = "android_signing_file_password",
    key_alias = "upload",
    keystore = "signing/test.keystore",
    password_file = "signing/password.txt",
)

sign_android(
    name = "hello_apk_signed_file_password",
    package = ":hello_apk_package",
    signing = ":android_signing_file_password",
    tags = ["manual"],
)

sign_android(
    name = "hello_aab_signed_file_password",
    package = ":hello_aab_package",
    signing = ":android_signing_file_password",
    tags = ["manual"],
)

sign_android(
    name = "hello_aab_signed_long_alias",
    package = ":hello_aab_package",
    signing = ":android_signing_long_alias",
    tags = ["manual"],
)

sign_android(
    name = "hello_apk_signed",
    package = ":hello_apk_package",
    signing = ":android_signing",
    tags = ["manual"],
)

sign_android(
    name = "hello_aab_signed",
    package = ":hello_aab_package",
    signing = ":android_signing",
    tags = ["manual"],
)

play_credentials(
    name = "play_credentials",
    # A throwaway keystore stands in for the service account key.
    service_account = ":signing/test.keystore",
    tags = ["manual"],
)

play_upload(
    name = "play_plan",
    artifact = ":hello_aab_package",
    credentials = ":play_credentials",
    tags = ["manual"],
)

py_test(
    name = "play_plan_test",
    srcs = ["play_plan_test.py"],
    args = [
        "$(rootpath :play_plan)",
        "$(rootpath :hello_aab_package)",
    ],
    data = [
        ":hello_aab_package",
        ":play_plan",
    ],
    main = "play_plan_test.py",
    tags = ["manual"],
)

play_status(
    name = "play_status",
    artifact = ":hello_aab_package",
    credentials = ":play_credentials",
    tags = ["manual"],
)

py_test(
    name = "play_status_test",
    srcs = ["play_status_test.py"],
    args = ["$(rootpath :play_status)"],
    data = [":play_status"],
    main = "play_status_test.py",
    tags = ["manual"],
)

# Queries by identity without building the app: no artifact in the action.
play_status(
    name = "play_status_metadata",
    identity = "com.example.helloworld",
    tags = ["manual"],
)

py_test(
    name = "play_status_metadata_test",
    srcs = ["play_status_metadata_test.py"],
    args = ["$(rootpath :play_status_metadata)"],
    data = [":play_status_metadata"],
    main = "play_status_metadata_test.py",
    tags = ["manual"],
)

# Reads only the artifact metadata, so the AAB is not built.
play_status(
    name = "play_status_metadata_only",
    artifact = ":hello_aab_package",
    artifact_details = False,
    identity = "com.example.helloworld",
    tags = ["manual"],
)

py_test(
    name = "play_status_metadata_only_test",
    srcs = ["play_status_metadata_test.py"],
    args = ["$(rootpath :play_status_metadata_only)"],
    data = [":play_status_metadata_only"],
    main = "play_status_metadata_test.py",
    tags = ["manual"],
)

# Publishes to the real Play Store; requires PLAY_SERVICE_ACCOUNT and network.
sh_test(
    name = "play_publish_test",
    srcs = ["play_publish.sh"],
    data = [
        ":play_plan",
        "//tools/store_upload",
    ],
    env = {
        "PLAN": "$(rootpath :play_plan)",
        "STORE_UPLOAD": "$(rootpath //tools/store_upload:store_upload)",
    },
    env_inherit = ["PLAY_SERVICE_ACCOUNT"],
    tags = [
        "local",
        "manual",
        "requires-network",
    ],
)

# Needs --android_platforms, e.g. --config=android_x86_64.
py_test(
    name = "aab_test",
    srcs = ["aab_test.py"],
    args = [
        "$(rootpath :hello_aab_package)",
        "$(rootpath :hello_apk_package)",
        "$(rootpath :hello_aab_deploy_script)",
        "$(rootpath :hello_apk_signed)",
        "$(rootpath :hello_aab_signed)",
        "$(rootpath :hello_aab_signed_long_alias)",
        "$(rootpath :hello_apk_signed_file_password)",
        "$(rootpath :hello_aab_signed_file_password)",
    ],
    data = [
        ":hello_aab_deploy_script",
        ":hello_aab_package",
        ":hello_aab_signed",
        ":hello_aab_signed_file_password",
        ":hello_aab_signed_long_alias",
        ":hello_apk_package",
        ":hello_apk_signed",
        ":hello_apk_signed_file_password",
    ],
    main = "aab_test.py",
    tags = ["manual"],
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
