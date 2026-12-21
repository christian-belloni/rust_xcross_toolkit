load("@rules_python//python:defs.bzl", "py_binary", "py_library", "py_test")

py_library(
    name = "notarize_lib",
    srcs = ["notarize.py"],
)

# Native backend: Apple's notarytool and stapler. The macOS packaging toolchain
# selects it, and that toolchain is exec-constrained to macOS.
py_binary(
    name = "native",
    srcs = ["native.py"],
    main = "native.py",
    visibility = ["//visibility:public"],
    deps = [":notarize_lib"],
)

# Portable backend: rcodesign from @rcodesign.
py_binary(
    name = "portable",
    srcs = ["portable.py"],
    data = ["@rules_apple_codesign//:rcodesign"],
    main = "portable.py",
    visibility = ["//visibility:public"],
    deps = [
        ":notarize_lib",
        "@rules_python//python/runfiles",
    ],
)

py_test(
    name = "notarize_test",
    srcs = ["notarize_test.py"],
    main = "notarize_test.py",
    deps = [":notarize_lib"],
)
