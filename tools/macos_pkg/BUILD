load("@rules_python//python:defs.bzl", "py_binary", "py_test")

py_binary(
    name = "macos_pkg",
    srcs = ["macos_pkg.py"],
    main = "macos_pkg.py",
    visibility = ["//visibility:public"],
    deps = ["//tools/payload_tree"],
)

py_test(
    name = "macos_pkg_test",
    srcs = ["macos_pkg_test.py"],
    main = "macos_pkg_test.py",
    deps = [":macos_pkg"],
)
