load("@rules_python//python:defs.bzl", "py_test")
load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("//rust_xcross_toolkit/deploy:signing.bzl", "signing_config")
load("//rust_xcross_toolkit/deploy/store:credentials.bzl", "microsoft_store_credentials")
load("//rust_xcross_toolkit/deploy/store:upload.bzl", "microsoft_store_upload")
load("//rust_xcross_toolkit/deploy/windows:appinstaller.bzl", "appinstaller")
load("//rust_xcross_toolkit/deploy/windows:msix.bzl", "msix_bundle", "msix_dependency", "msix_target_device")
load("//rust_xcross_toolkit/deploy/windows:msixbundle.bzl", "msixbundle")
load("//rust_xcross_toolkit/deploy/windows:signing.bzl", "sign_msix")

package(default_visibility = ["//visibility:public"])

_ASSETS = [
    "assets/SplashScreen.png",
    "assets/Square150x150Logo.png",
    "assets/Square44x44Logo.png",
    "assets/StoreLogo.png",
    "assets/Wide310x150Logo.png",
]

rust_binary(
    name = "hello",
    srcs = ["main.rs"],
    edition = "2024",
)

msix_dependency(
    name = "vclibs",
    package_name = "Microsoft.VCLibs.140.00",
    min_version = "14.0.0.0",
    publisher = "CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US",
)

msix_target_device(
    name = "desktop_19041",
    min_version = "10.0.19041.0",
)

msix_bundle(
    name = "hello_msix",
    app_list_entry = "none",
    application_extensions = """<uap:Extension Category="windows.protocol">
        <uap:Protocol Name="hello">
            <uap:DisplayName>Hello</uap:DisplayName>
        </uap:Protocol>
    </uap:Extension>""",
    assets = _ASSETS,
    background_color = "#0078D4",
    capabilities = ["internetClient"],
    default_tile_wide_logo = "Wide310x150Logo.png",
    description = "Hello world MSIX example",
    display_name = "Hello",
    executable = "hello.exe",
    identity_name = "com.example.hello",
    package_dependencies = [":vclibs"],
    package_extensions = """<uap:Extension Category="windows.appService" Executable="hello.exe" EntryPoint="Windows.FullTrustApplication">
        <uap:AppService Name="com.example.hello.service" />
    </uap:Extension>""",
    payload = {":hello": "hello.exe"},
    publisher = "CN=Example",
    resources_languages = [
        "en-US",
        "fr-FR",
    ],
    restricted_capabilities = ["unvirtualizedResources"],
    splash_screen_image = "SplashScreen.png",
    target_device_families = [":desktop_19041"],
)

msix_bundle(
    name = "hello_msix_minimal",
    assets = _ASSETS,
    entry_point = "Windows.PartialTrustApplication",
    executable = "hello.exe",
    identity_name = "com.example.hello.minimal",
    payload = {":hello": "hello.exe"},
    run_full_trust = False,
)

msix_bundle(
    name = "hello_msix_arm64",
    architecture = "arm64",
    assets = _ASSETS,
    executable = "hello.exe",
    identity_name = "com.example.hello",
    payload = {":hello": "hello.exe"},
)

msixbundle(
    name = "hello_bundle",
    packages = [
        ":hello_msix",
        ":hello_msix_arm64",
    ],
)

appinstaller(
    name = "hello_appinstaller",
    package = ":hello_msix",
    package_uri = "https://example.com/hello.msix",
    uri = "https://example.com/hello.appinstaller",
)

msix_bundle(
    name = "hello_framework_msix",
    assets = ["assets/StoreLogo.png"],
    framework = True,
    identity_name = "com.example.hello.framework",
    payload = {":hello": "hello.exe"},
)

msix_bundle(
    name = "hello_resource_msix",
    assets = ["assets/StoreLogo.png"],
    identity_name = "com.example.hello.resources",
    payload = {},
    resource_package = True,
)

signing_config(
    name = "hello_signing",
    certificate = "signing/test.pfx",
    # The committed test certificate has an empty password.
    password_env = "",
)

sign_msix(
    name = "hello_msix_signed",
    package = ":hello_msix",
    signing = ":hello_signing",
)

py_test(
    name = "hello_msix_test",
    srcs = ["msix_test.py"],
    args = [
        "$(rootpath :hello_msix)",
        "$(rootpath :hello_msix_minimal)",
        "$(rootpath :hello_bundle)",
        "$(rootpath :hello_appinstaller)",
        "$(rootpath :hello_framework_msix)",
        "$(rootpath :hello_resource_msix)",
        "$(rootpath :hello_msix_signed)",
    ],
    data = [
        ":hello_appinstaller",
        ":hello_bundle",
        ":hello_framework_msix",
        ":hello_msix",
        ":hello_msix_minimal",
        ":hello_msix_signed",
        ":hello_resource_msix",
    ],
    main = "msix_test.py",
)

microsoft_store_credentials(
    name = "windows_credentials",
    azure = "store_credentials/azure.json",
)

microsoft_store_upload(
    name = "windows_plan",
    application_id = "app-1",
    artifact = ":hello_msix",
    credentials = ":windows_credentials",
    identity = "com.example.hello",
)

# Publishes to the real Microsoft Store; requires WINDOWS_STORE_CREDENTIALS and network.
sh_test(
    name = "windows_publish_test",
    srcs = ["windows_publish.sh"],
    data = [
        ":windows_plan",
        "//tools/store_upload",
    ],
    env = {
        "PLAN": "$(rootpath :windows_plan)",
        "STORE_UPLOAD": "$(rootpath //tools/store_upload:store_upload)",
    },
    env_inherit = ["WINDOWS_STORE_CREDENTIALS"],
    tags = [
        "local",
        "manual",
        "requires-network",
    ],
)
