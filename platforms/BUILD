package(default_visibility = ["//visibility:public"])

# Windows host platform carrying the LLVM MSVC ABI constraint that rules_rs
# Windows Rust toolchains require. Selected with `common:windows` in .bazelrc.
platform(
    name = "local_windows_msvc",
    constraint_values = ["@llvm//constraints/windows/abi:msvc"],
    parents = ["@platforms//host"],
)

platform(
    name = "local_windows_gnullvm",
    constraint_values = ["@llvm//constraints/windows/abi:gnullvm"],
    parents = ["@platforms//host"],
)

# Target platform for cross-building Windows artifacts, e.g.:
#   bazel build --platforms=//platforms:windows_x86_64 \
#     --extra_toolchains=@llvm//toolchain:all //examples/hello_world:hello_world
platform(
    name = "windows_x86_64",
    constraint_values = [
        "@llvm//constraints/windows/abi:msvc",
        "@platforms//cpu:x86_64",
        "@platforms//os:windows",
    ],
)
