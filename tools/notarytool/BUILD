load("@rules_python//python:defs.bzl", "py_binary", "py_test")

py_binary(
    name = "notarize",
    srcs = ["notarize.py"],
    main = "notarize.py",
    visibility = ["//visibility:public"],
)

py_test(
    name = "notarize_test",
    srcs = ["notarize_test.py"],
    main = "notarize_test.py",
    deps = [":notarize"],
)
