"""Shared signing configuration."""

load(
    "//rust_xcross_toolkit/signing/private:config.bzl",
    _signing_config = "signing_config",
)

signing_config = _signing_config
