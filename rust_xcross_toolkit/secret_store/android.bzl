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
load("//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")
load("//rust_xcross_toolkit/store:providers.bzl", "StoreCredentialsInfo")

def _find(files, path):
    """Returns the file whose path ends with `path`, or None."""
    for file in files:
        if file.path == path or file.path.endswith("/" + path):
            return file
    return None

def _android_signing_impl(ctx):
    files = ctx.attr.secrets[DefaultInfo].files.to_list()

    # A keystore can hold several aliases: prefer the password of the selected
    # one and fall back to the shared key password.
    key_password = (
        _find(files, "android/keys/{}.password".format(ctx.attr.key_alias)) or
        _find(files, "android/key.password")
    )
    return [AndroidSigningInfo(
        key_alias = ctx.attr.key_alias,
        key_password = key_password,
        keystore = _find(files, "android/keystore.jks"),
        play_service_account = _find(files, "android/play-service-account.json"),
        store_password = _find(files, "android/keystore.password"),
        upload_certificate = (
            _find(files, "android/upload-certificate.pem") or
            _find(files, "android/upload-certificate.der") or
            _find(files, "android/upload-certificate.cer")
        ),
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

def _android_signing_config_impl(ctx):
    signing = ctx.attr.signing[AndroidSigningInfo]
    if not signing.keystore:
        fail("android_signing_config_from_secrets '%s': %s has no keystore" % (
            ctx.label.name,
            ctx.attr.signing.label,
        ))

    # The output is a checked copy: a wrong password or alias fails here
    # instead of inside apksigner.
    keystore = signing.keystore
    if ctx.attr.validate:
        keystore = ctx.actions.declare_file(ctx.label.name + ".jks")
        args = ctx.actions.args()
        args.add("--keystore", signing.keystore)
        args.add("--output", keystore)
        args.add("--alias", signing.key_alias)
        inputs = [signing.keystore]
        if signing.store_password:
            args.add("--store-password-file", signing.store_password)
            inputs.append(signing.store_password)
        if signing.key_password:
            args.add("--key-password-file", signing.key_password)
            inputs.append(signing.key_password)
        if signing.upload_certificate:
            args.add("--expected-certificate", signing.upload_certificate)
            inputs.append(signing.upload_certificate)
        ctx.actions.run(
            inputs = inputs,
            executable = ctx.attr._keystore_check[DefaultInfo].files_to_run,
            arguments = [args],
            outputs = [keystore],
            mnemonic = "KeystoreCheck",
            # The output is a copy of the keystore: never cache it.
            execution_requirements = {"no-cache": "1", "no-remote": "1"},
            progress_message = "Checking the keystore for %{label}",
        )

    return [
        SigningInfo(
            certificate = keystore,
            extra = {
                "key_alias": signing.key_alias,
                "key_password_env": ctx.attr.key_password_env,
                "key_password_file": signing.key_password,
                "key_password_path": "",
                "password_file": signing.store_password,
            },
            identity = signing.key_alias,
            password_env = ctx.attr.password_env,
            password_file = signing.store_password,
            password_path = "",
            platform = "android",
            timestamp_url = "",
        ),
        # Exposes the checked keystore so the validation is buildable on its own.
        DefaultInfo(files = depset([keystore])),
    ]

android_signing_config_from_secrets = rule(
    implementation = _android_signing_config_impl,
    attrs = {
        "key_password_env": attr.string(
            doc = "Environment variable for the key password, when there is no key password file.",
        ),
        "password_env": attr.string(
            doc = "Environment variable for the keystore password, when there is no password file.",
        ),
        "signing": attr.label(
            doc = "An android_signing target.",
            mandatory = True,
            providers = [AndroidSigningInfo],
        ),
        "validate": attr.bool(
            default = True,
            doc = "Check that the passwords open the keystore and the alias exists.",
        ),
        "_keystore_check": attr.label(
            cfg = "exec",
            default = Label("//tools/keystore_check"),
            executable = True,
        ),
    },
    doc = "Turns extracted Android signing material into SigningInfo.",
)

def _play_credentials_impl(ctx):
    signing = ctx.attr.signing[AndroidSigningInfo]
    if not signing.play_service_account:
        fail("play_credentials_from_signing '%s': %s has no Play service account" % (
            ctx.label.name,
            ctx.attr.signing.label,
        ))
    return [StoreCredentialsInfo(
        env = {},
        files = {"service_account": signing.play_service_account},
        store = "play",
        values = {},
    )]

play_credentials_from_signing = rule(
    implementation = _play_credentials_impl,
    attrs = {
        "signing": attr.label(
            doc = "An android_signing target with a Play service account.",
            mandatory = True,
            providers = [AndroidSigningInfo],
        ),
    },
    doc = "Builds Google Play credentials from extracted signing material.",
)
