package(default_visibility = ["//visibility:public"])

# Windows host platform carrying the LLVM MSVC ABI constraint that rules_rs
# Windows Rust toolchains require. Selected with `common:windows` in .bazelrc.
platform(
    name = "local_windows_msvc",
    constraint_values = ["@llvm//constraints/windows/abi:msvc"],
    parents = ["@platforms//host"],
)
