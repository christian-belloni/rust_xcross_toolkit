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

load("//rust_xcross_toolkit/secret_store:providers.bzl", "AndroidSigningInfo")

def _find(files, path):
    """Returns the file whose path ends with `path`, or None."""
    for file in files:
        if file.path == path or file.path.endswith("/" + path):
            return file
    return None

def _android_signing_impl(ctx):
    files = ctx.attr.secrets[DefaultInfo].files.to_list()
    return [AndroidSigningInfo(
        key_alias = ctx.attr.key_alias,
        key_password = _find(files, "android/key.password"),
        keystore = _find(files, "android/keystore.jks"),
        play_service_account = _find(files, "android/play-service-account.json"),
        store_password = _find(files, "android/keystore.password"),
    )]

android_signing = rule(
    implementation = _android_signing_impl,
    attrs = {
        "key_alias": attr.string(
            doc = "Key alias inside the keystore.",
            mandatory = True,
        ),
        "secrets": attr.label(
            doc = "Target whose files follow the secret conventions, e.g. the generated repository's :secrets filegroup.",
            mandatory = True,
        ),
    },
    doc = "Assembles Android signing material from conventional secret names.",
)
