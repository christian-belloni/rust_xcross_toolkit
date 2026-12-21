"""Helpers for consuming secret store repositories in BUILD files."""

load(
    "//rust_xcross_toolkit/secret_store/private:defs.bzl",
    _secret_file = "secret_file",
)

secret_file = _secret_file
