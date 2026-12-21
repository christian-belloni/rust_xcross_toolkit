"""Providers for signing rules."""

load("@rules_apple_codesign//:providers.bzl", _SigningInfo = "SigningInfo")

SigningInfo = _SigningInfo
