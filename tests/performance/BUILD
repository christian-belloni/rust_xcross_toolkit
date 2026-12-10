load(":fake.bzl", "uniffi_chain")

# A deep chain exercises transitive depset merging without compiling Rust.
# Profile //tests/performance:chain_49 with tests/performance/profile.sh.
uniffi_chain(
    name = "chain",
    length = 50,
)
