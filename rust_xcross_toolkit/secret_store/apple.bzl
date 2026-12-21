"""Apple signing material assembled from conventional secret names.

Paths are relative to the root of a secret repository:

```
apple/developer-id-application.p12     apple/developer-id-application.password
apple/developer-id-installer.p12       apple/developer-id-installer.password
apple/asc-key.p8
apple/profiles/<team-id>/<bundle-id>/app-store.mobileprovision
apple/profiles/<team-id>/<bundle-id>/development.mobileprovision
apple/profiles/<team-id>/<bundle-id>/ad-hoc.mobileprovision
```

`apple_signing` scans a target's files for those paths and returns every
provider it can build. Consumers require the provider they need, so they never
name the application or the secret files.
"""

load(
    "//rust_xcross_toolkit/secret_store/private:apple.bzl",
    _apple_profile = "apple_profile",
    _apple_profile_setup = "apple_profile_setup",
    _apple_signing = "apple_signing",
    _apple_signing_config = "apple_signing_config",
    _appstore_credentials_from_signing = "appstore_credentials_from_signing",
)

apple_profile = _apple_profile
apple_profile_setup = _apple_profile_setup
apple_signing = _apple_signing
apple_signing_config = _apple_signing_config
appstore_credentials_from_signing = _appstore_credentials_from_signing
