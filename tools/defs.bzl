"""Helpers for building the UniFFI bindgen tool."""

load("@rules_rs//rs:rust_binary.bzl", "rust_binary")

def uniffi_bindgen_tool(name, deps, **kwargs):
    """Builds the uniffi-bindgen CLI from the uniffi crate.

    Args:
        name: Name of the resulting `rust_binary`.
        deps: Crate dependencies; must include `uniffi` with the `cli` feature.
        **kwargs: Forwarded to `rust_binary`.
    """
    rust_binary(
        name = name,
        srcs = ["src/main.rs"],
        crate_name = "uniffi_bindgen_tool",
        edition = "2021",
        deps = deps,
        visibility = ["//visibility:public"],
        **kwargs
    )
