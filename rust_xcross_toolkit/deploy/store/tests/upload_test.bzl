"""Analysis tests for store upload validation."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test")
load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo", "StoreCredentialsInfo")
load("//rust_xcross_toolkit/deploy/store:providers.bzl", "StoreUploadInfo")
load("//rust_xcross_toolkit/deploy/store:upload.bzl", "play_upload", "store_upload")

def _fake_package_impl(ctx):
    out = ctx.actions.declare_file(ctx.label.name + "." + ctx.attr.kind)
    ctx.actions.write(out, "")
    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(
            artifact = out,
            metadata = {"artifact_kind": ctx.attr.kind},
            platform = "android",
        ),
    ]

_fake_package = rule(
    implementation = _fake_package_impl,
    attrs = {"kind": attr.string(default = "aab")},
)

def _fake_credentials_impl(ctx):
    return [StoreCredentialsInfo(env = {}, files = {}, store = ctx.attr.store, values = {})]

_fake_credentials = rule(
    implementation = _fake_credentials_impl,
    attrs = {"store": attr.string()},
)

def _valid_test(env, target):
    env.expect.that_target(target).has_provider(StoreUploadInfo)

def _failed_test(env, target):
    env.expect.that_target(target).has_provider(AnalysisFailureInfo)

def upload_tests(name):
    _fake_package(name = name + "_artifact")
    _fake_package(name = name + "_msix", kind = "msix")
    _fake_credentials(name = name + "_credentials", store = "play")
    _fake_credentials(name = name + "_windows_credentials", store = "windows")

    play_upload(
        name = name + "_valid",
        artifact = ":" + name + "_artifact",
        credentials = ":" + name + "_credentials",
        package_name = "com.example.app",
        tags = ["manual"],
    )
    analysis_test(
        name = name + "_valid_test",
        impl = _valid_test,
        target = name + "_valid",
    )

    store_upload(
        name = name + "_missing",
        artifact = ":" + name + "_msix",
        credentials = ":" + name + "_windows_credentials",
        settings = {},
        store = "windows",
        tags = ["manual"],
    )
    analysis_test(
        name = name + "_missing_test",
        expect_failure = True,
        impl = _failed_test,
        target = name + "_missing",
    )

    store_upload(
        name = name + "_unknown",
        artifact = ":" + name + "_artifact",
        credentials = ":" + name + "_credentials",
        settings = {
            "bogus": "x",
            "package_name": "com.example.app",
        },
        store = "play",
        tags = ["manual"],
    )
    analysis_test(
        name = name + "_unknown_test",
        expect_failure = True,
        impl = _failed_test,
        target = name + "_unknown",
    )
