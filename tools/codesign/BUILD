load("@rules_python//python:defs.bzl", "py_binary", "py_library", "py_test")

py_library(
    name = "codesign_lib",
    srcs = ["codesign.py"],
    deps = ["//tools/payload_tree"],
)

# Native backend: Apple's codesign. The macOS packaging toolchain selects it,
# and that toolchain is exec-constrained to macOS.
py_binary(
    name = "native",
    srcs = ["native.py"],
    main = "native.py",
    visibility = ["//visibility:public"],
    deps = [":codesign_lib"],
)

# Portable backend: rcodesign (apple-codesign) from @rcodesign.
py_binary(
    name = "portable",
    srcs = ["portable.py"],
    data = ["@rcodesign"],
    main = "portable.py",
    visibility = ["//visibility:public"],
    deps = [
        ":codesign_lib",
        "@rules_python//python/runfiles",
    ],
)

py_test(
    name = "codesign_test",
    srcs = ["codesign_test.py"],
    main = "codesign_test.py",
    deps = [":codesign_lib"],
)
