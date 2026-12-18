load("@rules_python//python:defs.bzl", "py_binary", "py_test")

py_binary(
    name = "macos_dmg",
    srcs = ["macos_dmg.py"],
    main = "macos_dmg.py",
    visibility = ["//visibility:public"],
    deps = ["//tools/payload_tree"],
)

py_test(
    name = "macos_dmg_test",
    srcs = ["macos_dmg_test.py"],
    main = "macos_dmg_test.py",
    deps = [":macos_dmg"],
)
