load("@rules_python//python:defs.bzl", "py_binary", "py_library", "py_test")

py_library(
    name = "lib",
    srcs = ["ipa_verify.py"],
)

py_binary(
    name = "ipa_verify",
    srcs = ["ipa_verify.py"],
    main = "ipa_verify.py",
    visibility = ["//visibility:public"],
)

py_test(
    name = "ipa_verify_test",
    srcs = ["ipa_verify_test.py"],
    main = "ipa_verify_test.py",
    deps = [":lib"],
)
