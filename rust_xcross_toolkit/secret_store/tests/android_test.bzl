"""Analysis tests for the Android secret conventions."""

load("@bazel_skylib//rules:build_test.bzl", "build_test")
load("@rules_testing//lib:analysis_test.bzl", "analysis_test")
load("//rust_xcross_toolkit/secret_store:android.bzl", "android_signing")
load("//rust_xcross_toolkit/secret_store:providers.bzl", "AndroidSigningInfo")

def _signing_test(env, target):
    # The provider is inferred from the conventional file names.
    env.expect.that_target(target).has_provider(AndroidSigningInfo)

def _check_password_impl(ctx):
    signing = ctx.attr.signing[AndroidSigningInfo]
    expected = ctx.file.expected
    if signing.key_password != expected:
        fail("key_password is {}, expected {}".format(signing.key_password, expected))
    return [DefaultInfo()]

_check_password = rule(
    implementation = _check_password_impl,
    attrs = {
        "expected": attr.label(
            allow_single_file = True,
            mandatory = True,
        ),
        "signing": attr.label(
            mandatory = True,
            providers = [AndroidSigningInfo],
        ),
    },
)

def android_tests(name):
    android_signing(
        name = name + "_signing",
        key_alias = "upload",
        secrets = "//examples/secret_store/fixtures:all",
    )
    analysis_test(
        name = name,
        impl = _signing_test,
        target = ":" + name + "_signing",
    )

    # The per-alias password wins over the shared one.
    _check_password(
        name = name + "_password_check",
        expected = "//examples/secret_store/fixtures:android/keys/upload.password",
        signing = ":" + name + "_signing",
    )
    build_test(
        name = name + "_password_test",
        targets = [":" + name + "_password_check"],
    )
