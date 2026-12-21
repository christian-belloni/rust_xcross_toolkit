"""Android signing configuration and rules."""

load(
    "//rust_xcross_toolkit/signing/private:android.bzl",
    _android_signing_config = "android_signing_config",
    _sign_android = "sign_android",
)

android_signing_config = _android_signing_config
sign_android = _sign_android
