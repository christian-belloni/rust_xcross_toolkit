"""MSIX signing rules."""

load(
    "//rust_xcross_toolkit/signing/private:windows.bzl",
    _sign_msix = "sign_msix",
)

sign_msix = _sign_msix
