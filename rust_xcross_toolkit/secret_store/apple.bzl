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

load("//rust_xcross_toolkit/secret_store:providers.bzl", "AdHocProfileInfo", "AppStoreProfileInfo", "AppleSigningInfo", "DevelopmentProfileInfo")
load("//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")
load("//rust_xcross_toolkit/store:providers.bzl", "StoreCredentialsInfo")

def _find(files, path):
    """Returns the file whose path ends with `path`, or None."""
    for file in files:
        if file.path == path or file.path.endswith("/" + path):
            return file
    return None

def _apple_signing_impl(ctx):
    files = ctx.attr.secrets[DefaultInfo].files.to_list()
    bundle = ctx.attr.bundle_id
    team = ctx.attr.team_id
    profiles = "apple/profiles/{}/{}".format(team, bundle)

    providers = [
        AppleSigningInfo(
            application_certificate = _find(files, "apple/developer-id-application.p12"),
            application_password = _find(files, "apple/developer-id-application.password"),
            asc_issuer_id = ctx.attr.asc_issuer_id,
            asc_key = _find(files, "apple/asc-key.p8"),
            asc_key_id = ctx.attr.asc_key_id,
            bundle_id = bundle,
            installer_certificate = _find(files, "apple/developer-id-installer.p12"),
            installer_password = _find(files, "apple/developer-id-installer.password"),
            team_id = team,
        ),
    ]
    for provider, kind in [
        (AppStoreProfileInfo, "app-store"),
        (DevelopmentProfileInfo, "development"),
        (AdHocProfileInfo, "ad-hoc"),
    ]:
        profile = _find(files, profiles + "/" + kind + ".mobileprovision")
        if profile:
            providers.append(provider(profile = profile))
    return providers

apple_signing = rule(
    implementation = _apple_signing_impl,
    attrs = {
        "asc_issuer_id": attr.string(
            doc = "App Store Connect issuer id (not a secret).",
        ),
        "asc_key_id": attr.string(
            doc = "App Store Connect key id (not a secret).",
        ),
        "bundle_id": attr.string(
            doc = "Application bundle id.",
            mandatory = True,
        ),
        "secrets": attr.label(
            doc = "Target whose files follow the secret conventions, e.g. the generated repository's :secrets filegroup.",
            mandatory = True,
        ),
        "team_id": attr.string(
            doc = "Apple team id.",
            mandatory = True,
        ),
    },
    doc = "Assembles Apple signing material from conventional secret names.",
)

def _apple_profile_impl(ctx):
    signing = ctx.attr.signing[AppleSigningInfo]
    provider = {
        "ad-hoc": AdHocProfileInfo,
        "app-store": AppStoreProfileInfo,
        "development": DevelopmentProfileInfo,
    }[ctx.attr.kind]
    if provider not in ctx.attr.signing:
        fail("apple_profile '%s': %s has no %s profile" % (
            ctx.label.name,
            ctx.attr.signing.label,
            ctx.attr.kind,
        ))
    profile = ctx.attr.signing[provider].profile

    # The output is a checked copy: an expired profile or one for another
    # bundle/team fails here instead of during signing.
    out = ctx.actions.declare_file(ctx.label.name + ".mobileprovision")
    args = ctx.actions.args()
    args.add("--input", profile)
    args.add("--output", out)
    args.add("--bundle-id", signing.bundle_id)
    args.add("--team-id", signing.team_id)
    ctx.actions.run(
        inputs = [profile],
        executable = ctx.attr._profile_check[DefaultInfo].files_to_run,
        arguments = [args],
        outputs = [out],
        mnemonic = "ProfileCheck",
        # The output is a copy of the profile: never cache it.
        execution_requirements = {"no-cache": "1", "no-remote": "1"},
        progress_message = "Checking provisioning profile for %{label}",
    )
    return [DefaultInfo(files = depset([out]))]

apple_profile = rule(
    implementation = _apple_profile_impl,
    attrs = {
        "kind": attr.string(
            default = "app-store",
            doc = "Profile kind to expose.",
            values = ["ad-hoc", "app-store", "development"],
        ),
        "signing": attr.label(
            doc = "An apple_signing target.",
            mandatory = True,
            providers = [AppleSigningInfo],
        ),
        "_profile_check": attr.label(
            cfg = "exec",
            default = Label("//tools/profile_check:profile_check"),
            executable = True,
        ),
    },
    doc = "Exposes one provisioning profile as a file (e.g. for rules_apple), validated for expiry, bundle id and team.",
)

def _apple_signing_config_impl(ctx):
    signing = ctx.attr.signing[AppleSigningInfo]
    if ctx.attr.role == "installer":
        certificate = signing.installer_certificate
        password = signing.installer_password
    else:
        certificate = signing.application_certificate
        password = signing.application_password
    if not certificate:
        fail("apple_signing_config '%s': %s has no %s certificate" % (
            ctx.label.name,
            ctx.attr.signing.label,
            ctx.attr.role,
        ))
    return [SigningInfo(
        certificate = certificate,
        extra = {},
        identity = ctx.attr.identity,
        password_env = ctx.attr.password_env,
        password_file = password,
        password_path = password.path if password else "",
        platform = "apple",
        timestamp_url = ctx.attr.timestamp_url,
    )]

apple_signing_config = rule(
    implementation = _apple_signing_config_impl,
    attrs = {
        "identity": attr.string(
            doc = "Signing identity (certificate common name), used by the native codesign.",
        ),
        "password_env": attr.string(
            default = "SIGNING_CERT_PASSWORD",
            doc = "Environment variable holding the certificate password, when there is no password file.",
        ),
        "role": attr.string(
            default = "application",
            doc = "Certificate to expose.",
            values = ["application", "installer"],
        ),
        "signing": attr.label(
            doc = "An apple_signing target.",
            mandatory = True,
            providers = [AppleSigningInfo],
        ),
        "timestamp_url": attr.string(
            doc = "RFC3161 timestamp server, where supported. No default.",
        ),
    },
    doc = "Turns extracted Apple signing material into SigningInfo.",
)

def _appstore_credentials_from_signing_impl(ctx):
    signing = ctx.attr.signing[AppleSigningInfo]
    if not signing.asc_key:
        fail("appstore_credentials_from_signing '%s': %s has no App Store Connect key" % (
            ctx.label.name,
            ctx.attr.signing.label,
        ))
    values = {}
    if signing.asc_key_id:
        values["key_id"] = signing.asc_key_id
    if signing.asc_issuer_id:
        values["issuer_id"] = signing.asc_issuer_id
    return [StoreCredentialsInfo(
        env = {},
        files = {signing.asc_key: "api_key"},
        store = "appstore",
        values = values,
    )]

appstore_credentials_from_signing = rule(
    implementation = _appstore_credentials_from_signing_impl,
    attrs = {
        "signing": attr.label(
            doc = "An apple_signing target with an App Store Connect key.",
            mandatory = True,
            providers = [AppleSigningInfo],
        ),
    },
    doc = "Builds App Store Connect credentials from extracted signing material.",
)
