load("@rules_java//java:defs.bzl", "java_binary", "java_library")
load("@rules_python//python:defs.bzl", "py_binary")

java_library(
    name = "signer_lib",
    srcs = ["MsixSign.java"],
    deps = [
        "@msix_signing_maven//:net_jsign_jsign_core",
        "@msix_signing_maven//:net_jsign_jsign_crypto",
    ],
)

java_binary(
    name = "msix_sign",
    main_class = "MsixSign",
    visibility = ["//visibility:public"],
    runtime_deps = [":signer_lib"],
)

# Optional, non-hermetic signer for Windows (requires signtool on PATH).
py_binary(
    name = "signtool_signer",
    srcs = ["signtool_signer.py"],
    main = "signtool_signer.py",
    visibility = ["//visibility:public"],
)
