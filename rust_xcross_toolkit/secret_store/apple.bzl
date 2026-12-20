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

# Interactive setup script: ensures a profile is in the secret store.
_SETUP_SCRIPT = """#!/usr/bin/env bash
set -euo pipefail

TEAM="@TEAM@"
TEAM_ID="@TEAM_ID@"
BUNDLE_ID="@BUNDLE_ID@"
KIND="@KIND@"
SECRET="apple/profiles/${TEAM_ID}/${BUNDLE_ID}/${KIND}.mobileprovision"

resolve() {
    local rel="$1" base prefix
    for base in "${RUNFILES_DIR:-}" "$0.runfiles"; do
        [ -d "$base" ] || continue
        for prefix in @PREFIXES@; do
            if [ -x "$base/$prefix/$rel" ]; then
                echo "$base/$prefix/$rel"
                return 0
            fi
        done
    done
    return 1
}

SECRETCTL=$(resolve "@SECRETCTL@") || { echo "cannot find secretctl in runfiles" >&2; exit 1; }
PROFILE_CHECK=$(resolve "@PROFILE_CHECK@") || { echo "cannot find profile_check in runfiles" >&2; exit 1; }

work=$(mktemp -d "${TMPDIR:-/tmp}/apple-profile-setup.XXXXXX")
trap 'rm -rf "$work"' EXIT
profile="$work/profile.mobileprovision"

check() {
    if ! "$SECRETCTL" get --team "$TEAM" --secret "$SECRET" --output "$profile" 2>"$work/get.err"; then
        cat "$work/get.err" >&2
        return 1
    fi
    "$PROFILE_CHECK" --input "$profile" --output "$work/validated.mobileprovision" \\
        --bundle-id "$BUNDLE_ID" --team-id "$TEAM_ID"
}

if check; then
    echo "Profile $SECRET is present and valid."
    exit 0
fi

echo "Profile $SECRET is missing or invalid."
while true; do
    read -r -p "[c]reate / [d]ownload / [i]mport / [q]uit: " choice || choice=q
    case "$choice" in
        c|C)
            "$SECRETCTL" apple profile --team "$TEAM" --bundle-id "$BUNDLE_ID" --kind "$KIND" --yes
            ;;
        d|D)
            "$SECRETCTL" apple profile --team "$TEAM" --bundle-id "$BUNDLE_ID" --kind "$KIND" --no-create
            ;;
        i|I)
            read -r -p "Profile to import: " input
            "$SECRETCTL" apple import --team "$TEAM" --input "$input" --bundle-id "$BUNDLE_ID"
            ;;
        q|Q)
            exit 1
            ;;
        *)
            continue
            ;;
    esac
    if check; then
        echo "Profile $SECRET is present and valid."
        exit 0
    fi
    echo "Profile $SECRET is still missing or invalid."
done
"""

def _runfile_path(ctx, file):
    """The workspace-relative path of a file, without the repo prefix."""
    path = file.short_path
    repo = file.owner.workspace_name if file.owner else ""
    if repo and path.startswith("../" + repo + "/"):
        path = path[len("../" + repo + "/"):]
    return path

def _apple_profile_setup_impl(ctx):
    secretctl = ctx.attr.secretctl[DefaultInfo].files_to_run
    profile_check = ctx.attr._profile_check[DefaultInfo].files_to_run

    # Runfiles roots differ by Bazel version and mode: _main for the main
    # repository, the module name for the toolkit when it is a dependency.
    prefixes = ["_main", ctx.workspace_name, ctx.attr.secretctl.label.workspace_name]
    seen = []
    for prefix in prefixes:
        if prefix and prefix not in seen:
            seen.append(prefix)

    content = _SETUP_SCRIPT
    for key, value in {
        "BUNDLE_ID": ctx.attr.bundle_id,
        "KIND": ctx.attr.kind,
        "PREFIXES": " ".join(seen),
        "PROFILE_CHECK": _runfile_path(ctx, profile_check.executable),
        "SECRETCTL": _runfile_path(ctx, secretctl.executable),
        "TEAM_ID": ctx.attr.team_id,
        "TEAM": ctx.attr.team,
    }.items():
        content = content.replace("@" + key + "@", value)

    script = ctx.actions.declare_file(ctx.label.name + ".sh")
    ctx.actions.write(script, content, is_executable = True)

    runfiles = ctx.runfiles(files = [secretctl.executable, profile_check.executable])
    runfiles = runfiles.merge(ctx.attr.secretctl[DefaultInfo].default_runfiles)
    runfiles = runfiles.merge(ctx.attr._profile_check[DefaultInfo].default_runfiles)
    return [DefaultInfo(executable = script, runfiles = runfiles)]

apple_profile_setup = rule(
    implementation = _apple_profile_setup_impl,
    attrs = {
        "bundle_id": attr.string(
            doc = "Application bundle id.",
            mandatory = True,
        ),
        "kind": attr.string(
            default = "app-store",
            doc = "Profile kind to ensure.",
            values = ["ad-hoc", "app-store", "development"],
        ),
        "secretctl": attr.label(
            cfg = "exec",
            default = Label("//tools/secretctl:secretctl"),
            doc = "The secretctl executable.",
            executable = True,
        ),
        "team": attr.string(
            doc = "Team on the secret server.",
            mandatory = True,
        ),
        "team_id": attr.string(
            doc = "Apple team id.",
            mandatory = True,
        ),
        "_profile_check": attr.label(
            cfg = "exec",
            default = Label("//tools/profile_check:profile_check"),
            executable = True,
        ),
    },
    doc = "An executable (`bazel run`) that ensures a provisioning profile is in the secret store, prompting to create, download or import it. Reads the identity, credentials and passphrase from SECRETCTL_KEY_PATH, SECRETCTL_CREDENTIALS and SECRETCTL_PASSWORD (or SECRETCTL_PASSWORD_PATH).",
    executable = True,
)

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
    available = {
        "application": bool(_find(files, "apple/developer-id-application.p12")),
        "asc-key": bool(_find(files, "apple/asc-key.p8")),
        "installer": bool(_find(files, "apple/developer-id-installer.p12")),
    }
    for provider, kind in [
        (AppStoreProfileInfo, "app-store"),
        (DevelopmentProfileInfo, "development"),
        (AdHocProfileInfo, "ad-hoc"),
    ]:
        profile = _find(files, profiles + "/" + kind + ".mobileprovision")
        available[kind] = bool(profile)
        if profile:
            providers.append(provider(profile = profile))

    # Fail at analysis time instead of leaving an empty provider field for a
    # consumer to trip over.
    for role in ctx.attr.require:
        if role not in available:
            fail("apple_signing '%s': unknown require role '%s'" % (ctx.label.name, role))
        if not available[role]:
            fail("apple_signing '%s': %s has no %s material" % (
                ctx.label.name,
                ctx.attr.secrets.label,
                role,
            ))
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
        "require": attr.string_list(
            doc = "Material that must be present: application, installer, asc-key, app-store, development or ad-hoc.",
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
    # bundle/team fails here instead of during signing. The metadata JSON
    # (expiry, bundle, team, certificates) is available as the "metadata"
    # output group.
    out = ctx.actions.declare_file(ctx.label.name + ".mobileprovision")
    metadata = ctx.actions.declare_file(ctx.label.name + ".metadata.json")
    args = ctx.actions.args()
    args.add("--input", profile)
    args.add("--output", out)
    args.add("--metadata", metadata)
    args.add("--bundle-id", signing.bundle_id)
    args.add("--team-id", signing.team_id)
    if ctx.attr.min_days:
        args.add("--min-days", ctx.attr.min_days)
    inputs = [profile]

    # Matching the signing certificate is opt-in: fixtures and existing
    # repositories may not carry a real PKCS#12 bundle.
    if ctx.attr.match_certificates:
        if not signing.application_certificate or not signing.application_password:
            fail("apple_profile '%s': %s has no application certificate to match" % (
                ctx.label.name,
                ctx.attr.signing.label,
            ))
        args.add("--p12", signing.application_certificate)
        args.add("--password-path", signing.application_password)
        inputs.extend([signing.application_certificate, signing.application_password])
    ctx.actions.run(
        inputs = inputs,
        executable = ctx.attr._profile_check[DefaultInfo].files_to_run,
        arguments = [args],
        outputs = [out, metadata],
        mnemonic = "ProfileCheck",
        # The output is a copy of the profile: never cache it.
        execution_requirements = {"no-cache": "1", "no-remote": "1"},
        progress_message = "Checking provisioning profile for %{label}",
    )
    return [
        DefaultInfo(files = depset([out])),
        OutputGroupInfo(metadata = depset([metadata])),
    ]

apple_profile = rule(
    implementation = _apple_profile_impl,
    attrs = {
        "kind": attr.string(
            default = "app-store",
            doc = "Profile kind to expose.",
            values = ["ad-hoc", "app-store", "development"],
        ),
        "match_certificates": attr.bool(
            doc = "Require the profile to contain the application signing certificate.",
        ),
        "min_days": attr.int(
            doc = "Fail when the profile expires sooner than this many days.",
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
    doc = "Exposes one provisioning profile as a file (e.g. for rules_apple), validated for expiry, bundle id and team. The \"metadata\" output group has the expiry/bundle/team/certificate JSON.",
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
        files = {"api_key": signing.asc_key},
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
