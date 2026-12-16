#!/usr/bin/env python3
"""Builds a macOS installer package (.pkg) from an archive containing a .app.

Optionally signs the component package with a Developer ID Installer identity,
importing the certificate into a temporary keychain.
"""

import argparse
import os
import plistlib
import subprocess
import tempfile
import zipfile


def find_app(names):
    """Returns the top-level .app bundle name in a zip listing."""
    apps = sorted(
        {name.split("/")[0] for name in names if name.split("/")[0].endswith(".app")}
    )
    if not apps:
        raise ValueError("no .app bundle found in the archive")
    return apps[0]


def find_tool(name):
    """Resolves an Xcode tool through xcrun, honoring DEVELOPER_DIR."""
    result = subprocess.run(
        ["/usr/bin/xcrun", "--find", name],
        check=True,
        capture_output=True,
        text=True,
    )
    return result.stdout.strip()


def extract(archive, destination):
    """Extracts the archive into destination and returns the .app name."""
    with zipfile.ZipFile(archive) as bundle:
        app = find_app(bundle.namelist())
        bundle.extractall(destination)
    return app


def password_from_env(name, environ):
    """Returns the password from the named variable, failing if it is unset."""
    if not name:
        return ""
    value = environ.get(name)
    if value is None:
        raise SystemExit("environment variable {} is not set".format(name))
    return value


def bundle_metadata(app_path):
    """Returns (identifier, version) from an app's Info.plist."""
    with open(os.path.join(app_path, "Contents", "Info.plist"), "rb") as f:
        plist = plistlib.load(f)
    identifier = plist.get("CFBundleIdentifier", "")
    version = plist.get("CFBundleShortVersionString") or plist.get("CFBundleVersion") or ""
    return identifier, version


def import_commands(security, keychain, keychain_password, certificate, certificate_password):
    """Returns the commands that import a certificate into a temporary keychain."""
    return [
        [security, "create-keychain", "-p", keychain_password, keychain],
        [security, "set-keychain-settings", "-lut", "21600", keychain],
        [security, "unlock-keychain", "-p", keychain_password, keychain],
        [
            security, "import", certificate,
            "-k", keychain,
            "-P", certificate_password,
            "-T", "/usr/bin/codesign",
            "-T", "/usr/bin/productbuild",
        ],
        [
            security, "set-key-partition-list",
            "-S", "apple-tool:,apple:",
            "-k", keychain_password,
            keychain,
        ],
    ]


def signing_env(home):
    """Returns an environment with HOME redirected for keychain operations."""
    env = dict(os.environ)
    env["HOME"] = home
    return env


def productbuild_argv(productbuild, component, output, identity, keychain):
    """Builds the product archive, signing the final .pkg when an identity is given."""
    argv = [productbuild, "--package", component]
    if identity:
        argv += ["--sign", identity]
        if keychain:
            argv += ["--keychain", keychain]
    return argv + [output]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--archive", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--identifier", default="")
    parser.add_argument("--version", default="")
    parser.add_argument("--install-location", default="/Applications")
    parser.add_argument("--sign-identity", default="")
    parser.add_argument("--certificate", default="")
    parser.add_argument("--password-env", default="")
    args = parser.parse_args()

    with tempfile.TemporaryDirectory() as work:
        payload = os.path.join(work, "payload")
        os.makedirs(payload)
        app = extract(args.archive, payload)

        identifier = args.identifier
        version = args.version
        if not identifier or not version:
            found_identifier, found_version = bundle_metadata(os.path.join(payload, app))
            identifier = identifier or found_identifier
            version = version or found_version
        if not identifier:
            raise SystemExit("cannot determine the bundle identifier; pass --identifier")
        if not version:
            raise SystemExit("cannot determine the version; pass --version")

        component = os.path.join(work, "component.pkg")
        subprocess.run(
            [
                find_tool("pkgbuild"),
                "--root", payload,
                "--identifier", identifier,
                "--version", version,
                "--install-location", args.install_location,
                component,
            ],
            check=True,
        )

        signed = component
        if args.sign_identity:
            if not args.certificate:
                raise SystemExit("--certificate is required with --sign-identity")
            certificate_password = password_from_env(args.password_env, os.environ)
            keychain = os.path.join(work, "signing.keychain-db")
            keychain_password = "uniffi-signing"
            security = "/usr/bin/security"

            for command in import_commands(
                security,
                keychain,
                keychain_password,
                args.certificate,
                certificate_password,
            ):
                # security writes keychain state under $HOME; keep it in the sandbox.
                subprocess.run(command, check=True, env=signing_env(work))

            # Sign the final product: productbuild re-wraps the component.
            subprocess.run(
                productbuild_argv(
                    find_tool("productbuild"),
                    component,
                    args.output,
                    args.sign_identity,
                    keychain,
                ),
                check=True,
                env=signing_env(work),
            )
            subprocess.run([security, "delete-keychain", keychain], check=False)
        else:
            subprocess.run(
                productbuild_argv(find_tool("productbuild"), component, args.output, "", ""),
                check=True,
            )

        print("Packaged %s" % app)


if __name__ == "__main__":
    main()
