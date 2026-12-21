"""macOS notarization.

Notarization is non-hermetic (network + Apple credentials), so the action is
marked no-cache/no-remote and targets are expected to be manual.
"""

load(
    "//rust_xcross_toolkit/signing/private:apple.bzl",
    _notarize = "notarize",
    _sign_macos = "sign_macos",
)

notarize = _notarize
sign_macos = _sign_macos
