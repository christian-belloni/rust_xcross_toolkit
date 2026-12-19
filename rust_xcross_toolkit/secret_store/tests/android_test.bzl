"""Analysis tests for the Android secret conventions."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test")
load("//rust_xcross_toolkit/secret_store:android.bzl", "android_signing")
load("//rust_xcross_toolkit/secret_store:providers.bzl", "AndroidSigningInfo")

def _signing_test(env, target):
    # The provider is inferred from the conventional file names.
    env.expect.that_target(target).has_provider(AndroidSigningInfo)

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
