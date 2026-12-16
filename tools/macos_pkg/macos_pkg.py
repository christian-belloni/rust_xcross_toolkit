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


_MACHO_MAGIC = [
    b"\xca\xfe\xba\xbe",
    b"\xce\xfa\xed\xfe",
    b"\xcf\xfa\xed\xfe",
    b"\xfe\xed\xfa\xce",
    b"\xfe\xed\xfa\xcf",
]


def is_macho(path):
    """Returns whether the file starts with a Mach-O magic number."""
    try:
        with open(path, "rb") as f:
            return f.read(4) in _MACHO_MAGIC
    except OSError:
        return False


def signature_details(output):
    """Parses `codesign -dv --verbose=4` output."""
    details = {"authority": "", "runtime": False, "timestamp": ""}
    for line in output.splitlines():
        if line.startswith("Authority=") and not details["authority"]:
            details["authority"] = line.split("=", 1)[1]
        elif line.startswith("Timestamp="):
            details["timestamp"] = line.split("=", 1)[1]
        elif line.startswith("Runtime Version=") or "runtime" in line and line.startswith("flags="):
            details["runtime"] = True
    return details


def notarization_problems(details):
    """Returns the notarization prerequisites a signature fails."""
    problems = []
    if not details["authority"].startswith("Developer ID Application"):
        problems.append("not signed with a Developer ID Application certificate")
    if not details["timestamp"]:
        problems.append("missing a secure timestamp")
    if not details["runtime"]:
        problems.append("hardened runtime is not enabled")
    return problems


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
    parser.add_argument(
        "--verify",
        default="signature",
        choices=["none", "signature", "notarization"],
    )
    args = parser.parse_args()

    with tempfile.TemporaryDirectory() as work:
        payload = os.path.join(work, "payload")
        os.makedirs(payload)
        app = extract(args.archive, payload)

        if args.verify != "none":
            app_path = os.path.join(payload, app)
            codesign = find_tool("codesign")
            problems = []

            result = subprocess.run(
                [codesign, "--verify", "--deep", "--strict", app_path],
                capture_output=True,
                text=True,
            )
            if result.returncode != 0:
                problems.append("codesign verification failed:\n" + result.stderr)

            if args.verify == "notarization":
                for root, _, names in os.walk(app_path):
                    for name in names:
                        path = os.path.join(root, name)
                        if not is_macho(path):
                            continue
                        details = subprocess.run(
                            [codesign, "-dv", "--verbose=4", path],
                            capture_output=True,
                            text=True,
                        )
                        for problem in notarization_problems(signature_details(details.stderr)):
                            problems.append("{}: {}".format(path, problem))

            if problems:
                raise SystemExit("\n".join(problems))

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
