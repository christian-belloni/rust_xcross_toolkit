load("@rules_python//python:defs.bzl", "py_test")
load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("//deploy/windows:appinstaller.bzl", "appinstaller")
load("//deploy/windows:msix.bzl", "msix_bundle")
load("//deploy/windows:msixbundle.bzl", "msixbundle")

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
    package_extensions = """<uap:Extension Category="windows.appService" Executable="hello.exe" EntryPoint="Windows.FullTrustApplication">
        <uap:AppService Name="com.example.hello.service" />
    </uap:Extension>""",
    payload = {":hello": "hello.exe"},
    publisher = "CN=Example",
    restricted_capabilities = ["unvirtualizedResources"],
    splash_screen_image = "SplashScreen.png",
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

py_test(
    name = "hello_msix_test",
    srcs = ["msix_test.py"],
    args = [
        "$(rootpath :hello_msix)",
        "$(rootpath :hello_msix_minimal)",
        "$(rootpath :hello_bundle)",
        "$(rootpath :hello_appinstaller)",
    ],
    data = [
        ":hello_appinstaller",
        ":hello_bundle",
        ":hello_msix",
        ":hello_msix_minimal",
    ],
    main = "msix_test.py",
)
