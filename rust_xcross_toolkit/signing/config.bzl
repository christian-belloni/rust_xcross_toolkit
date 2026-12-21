"""Shared signing configuration."""

load("@rules_apple_codesign//:signing.bzl", _signing_config = "signing_config")

signing_config = _signing_config
