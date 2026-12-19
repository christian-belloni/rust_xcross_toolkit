load("@bazel_skylib//rules:build_test.bzl", "build_test")
load("@rules_python//python:defs.bzl", "py_test")

py_test(
    name = "binaries_changed_test",
    srcs = ["binaries_changed_test.py"],
    main = "binaries_changed_test.py",
    deps = ["//ci:binaries_changed"],
)

# Smoke tests: everything in the examples must analyze and build.
# Apple/Android targets are covered by the platform test jobs.
build_test(
    name = "examples_build_test",
    target_compatible_with = ["@platforms//os:macos"],
    targets = [
        "//examples/hello_world:hello_world",
        "//examples/hello_world:hello_world_android",
        "//examples/hello_world:hello_world_kotlin",
        "//examples/hello_world:hello_world_swift",
        "//examples/secret_store:signing",
    ],
)
