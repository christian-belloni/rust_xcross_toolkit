"""Analysis tests for the Apple secret conventions."""

load("@bazel_skylib//rules:build_test.bzl", "build_test")
load("@rules_testing//lib:analysis_test.bzl", "analysis_test")
load("//rust_xcross_toolkit/secret_store:apple.bzl", "apple_profile", "apple_profile_setup", "apple_signing")
load("//rust_xcross_toolkit/secret_store:providers.bzl", "AdHocProfileInfo", "AppStoreProfileInfo", "AppleSigningInfo", "DevelopmentProfileInfo", "MacAppStoreProfileInfo", "MacDevelopmentProfileInfo", "MacDirectProfileInfo")

def _signing_test(env, target):
    # Every provider is inferred from the conventional file names.
    env.expect.that_target(target).has_provider(AppleSigningInfo)
    env.expect.that_target(target).has_provider(AppStoreProfileInfo)
    env.expect.that_target(target).has_provider(DevelopmentProfileInfo)
    env.expect.that_target(target).has_provider(AdHocProfileInfo)
    env.expect.that_target(target).has_provider(MacAppStoreProfileInfo)
    env.expect.that_target(target).has_provider(MacDevelopmentProfileInfo)
    env.expect.that_target(target).has_provider(MacDirectProfileInfo)

def _profile_setup_test(env, target):
    env.expect.that_target(target).executable().basename().equals("apple_profile_setup.sh")

def apple_tests(name):
    apple_signing(
        name = name + "_signing",
        bundle_id = "com.example.app",
        team_id = "TEAM1234",
        secrets = "//examples/secret_store/fixtures:all",
    )
    analysis_test(
        name = name,
        impl = _signing_test,
        target = ":" + name + "_signing",
    )
    apple_profile_setup(
        name = name + "_profile_setup",
        bundle_id = "com.example.app",
        kind = "app-store",
        team = "my_team",
        team_id = "TEAM1234",
    )
    analysis_test(
        name = name + "_setup",
        impl = _profile_setup_test,
        target = ":" + name + "_profile_setup",
    )
    apple_profile(
        name = name + "_mac_app_store_profile",
        kind = "mac-app-store",
        signing = ":" + name + "_signing",
    )
    apple_profile(
        name = name + "_mac_direct_profile",
        kind = "mac-direct",
        signing = ":" + name + "_signing",
    )
    build_test(
        name = name + "_mac_profiles",
        targets = [
            ":" + name + "_mac_app_store_profile",
            ":" + name + "_mac_direct_profile",
        ],
    )
