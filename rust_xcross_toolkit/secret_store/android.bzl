"""Android signing material assembled from conventional secret names.

Paths are relative to the root of a secret repository:

```
android/keystore.jks            android/keystore.password
android/key.password
android/play-service-account.json
```

The keystore is team-scoped: one keystore can sign many applications. The key
alias is the one non-file input, so it is a required attribute.
"""

load(
    "//rust_xcross_toolkit/secret_store/private:android.bzl",
    _android_signing = "android_signing",
    _android_signing_config_from_secrets = "android_signing_config_from_secrets",
    _play_credentials_from_signing = "play_credentials_from_signing",
)

android_signing = _android_signing
android_signing_config_from_secrets = _android_signing_config_from_secrets
play_credentials_from_signing = _play_credentials_from_signing
