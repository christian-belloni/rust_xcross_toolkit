"""Analysis tests for the Apple secret conventions."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test")
load("//rust_xcross_toolkit/secret_store:apple.bzl", "apple_profile", "apple_profile_setup", "apple_signing")
load("//rust_xcross_toolkit/secret_store:providers.bzl", "AdHocProfileInfo", "AppStoreProfileInfo", "AppleSigningInfo", "DevelopmentProfileInfo")

def _signing_test(env, target):
    # Every provider is inferred from the conventional file names.
    env.expect.that_target(target).has_provider(AppleSigningInfo)
    env.expect.that_target(target).has_provider(AppStoreProfileInfo)
    env.expect.that_target(target).has_provider(DevelopmentProfileInfo)
    env.expect.that_target(target).has_provider(AdHocProfileInfo)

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
