load("@rules_python//python:defs.bzl", "py_library", "py_test")

py_library(
    name = "payload_tree",
    srcs = ["payload_tree.py"],
    visibility = ["//visibility:public"],
)

py_test(
    name = "payload_tree_test",
    srcs = ["payload_tree_test.py"],
    main = "payload_tree_test.py",
    deps = [":payload_tree"],
)
