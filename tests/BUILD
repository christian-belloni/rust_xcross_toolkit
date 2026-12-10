load("@bazel_skylib//rules:build_test.bzl", "build_test")

# Smoke tests: everything in the examples must analyze and build.
build_test(
    name = "examples_build_test",
    targets = [
        "//examples/hello_world:hello_world",
        "//examples/hello_world:hello_world_android",
        "//examples/hello_world:hello_world_kotlin",
        "//examples/hello_world:hello_world_swift",
    ],
)
