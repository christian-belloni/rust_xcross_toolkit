load("@rules_python//python:defs.bzl", "py_binary", "py_library", "py_test")

py_library(
    name = "lib",
    srcs = ["msix_sign_lib.py"],
)

py_binary(
    name = "msix_sign",
    srcs = ["msix_sign.py"],
    main = "msix_sign.py",
    visibility = ["//visibility:public"],
    deps = [":lib"],
)

py_test(
    name = "msix_sign_test",
    srcs = ["msix_sign_test.py"],
    main = "msix_sign_test.py",
    deps = [":lib"],
)
