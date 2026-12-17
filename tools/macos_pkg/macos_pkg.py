#!/usr/bin/env python3
"""Builds a macOS installer package (.pkg) from an archive containing a .app.

Optionally signs the component package with a Developer ID Installer identity,
importing the certificate into a temporary keychain.
"""

import argparse
import os
import plistlib
import stat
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
    """Extracts the archive into destination and returns the .app name.

    Preserves Unix modes and symlinks, which `zipfile.extractall` drops.
    """
    with zipfile.ZipFile(archive) as bundle:
        app = find_app(bundle.namelist())
        for info in bundle.infolist():
            mode = info.external_attr >> 16
            path = os.path.join(destination, info.filename)
            if stat.S_ISLNK(mode):
                os.makedirs(os.path.dirname(path), exist_ok=True)
                if os.path.lexists(path):
                    os.remove(path)
                os.symlink(bundle.read(info).decode(), path)
                continue
            extracted = bundle.extract(info, destination)
            if mode:
                os.chmod(extracted, mode & 0o777)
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


def password(path, env_name, environ):
    """Reads a password from a file path when given, else from the environment."""
    if path:
        with open(path) as f:
            return f.read().strip()
    return password_from_env(env_name, environ)


def bundle_metadata(app_path):
    """Returns (identifier, version) from an app's Info.plist."""
    with open(os.path.join(app_path, "Contents", "Info.plist"), "rb") as f:
        plist = plistlib.load(f)
    identifier = plist.get("CFBundleIdentifier", "")
    version = plist.get("CFBundleShortVersionString") or plist.get("CFBundleVersion") or ""
    return identifier, version


def keychain_setup_commands(security, keychain, keychain_password):
    """Returns the commands that create and unlock the temporary keychain."""
    return [
        [security, "create-keychain", "-p", keychain_password, keychain],
        [security, "set-keychain-settings", "-lut", "21600", keychain],
        [security, "unlock-keychain", "-p", keychain_password, keychain],
    ]


def import_command(security, keychain, certificate, certificate_password):
    return [
        security, "import", certificate,
        "-k", keychain,
        "-P", certificate_password,
        "-T", "/usr/bin/codesign",
        "-T", "/usr/bin/productbuild",
    ]


def keychain_partition_command(security, keychain, keychain_password):
    return [
        security, "set-key-partition-list",
        "-S", "apple-tool:,apple:",
        "-k", keychain_password,
        keychain,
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


def sign_order(app_path):
    """Returns paths to sign inside-out: Mach-O files, nested bundles, then the app."""
    files = []
    bundles = []
    for root, directories, names in os.walk(app_path):
        for directory in directories:
            if directory.endswith((".app", ".appex", ".bundle", ".framework", ".xpc")):
                bundles.append(os.path.join(root, directory))
        for name in names:
            path = os.path.join(root, name)
            if is_macho(path):
                files.append(path)

    def depth(path):
        return path.count(os.sep)

    return (
        sorted(files, key=depth, reverse=True)
        + sorted(bundles, key=depth, reverse=True)
        + [app_path]
    )


def resign_argv(codesign, identity, keychain, path, entitlements):
    argv = [
        codesign, "--force",
        "--options", "runtime",
        "--timestamp",
        "--sign", identity,
    ]
    if keychain:
        argv += ["--keychain", keychain]
    if entitlements:
        argv += ["--entitlements", entitlements]
    return argv + [path]


def extract_entitlements(codesign, path, output):
    """Writes the item's existing entitlements and returns the file (or "")."""
    result = subprocess.run(
        [codesign, "-d", "--entitlements", ":-", path],
        capture_output=True,
        text=True,
    )
    content = result.stdout.strip()
    if not content:
        return ""
    with open(output, "w") as f:
        f.write(content)
    return output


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
    parser.add_argument("--password-path", default="")
    parser.add_argument("--keychain", default="")
    parser.add_argument("--app-sign-identity", default="")
    parser.add_argument("--app-certificate", default="")
    parser.add_argument("--app-password-env", default="")
    parser.add_argument("--app-password-path", default="")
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

        installer_signing = bool(args.sign_identity)
        app_signing = bool(args.app_sign_identity)
        keychain = args.keychain
        created_keychain = False
        security = "/usr/bin/security"

        certificates = [
            (args.certificate if installer_signing else "", args.password_env, args.password_path),
            (args.app_certificate if app_signing else "", args.app_password_env, args.app_password_path),
        ]
        if any(certificate for certificate, _, _ in certificates):
            keychain = os.path.join(work, "signing.keychain-db")
            created_keychain = True
            for command in keychain_setup_commands(security, keychain, "uniffi-signing"):
                subprocess.run(command, check=True, env=signing_env(work))

            imported = []
            for certificate, password_env, password_path in certificates:
                if not certificate or certificate in imported:
                    continue
                # security writes keychain state under $HOME; keep it in the sandbox.
                subprocess.run(
                    import_command(
                        security,
                        keychain,
                        certificate,
                        password(password_path, password_env, os.environ),
                    ),
                    check=True,
                    env=signing_env(work),
                )
                imported.append(certificate)

            subprocess.run(
                keychain_partition_command(security, keychain, "uniffi-signing"),
                check=True,
                env=signing_env(work),
            )

        if app_signing:
            codesign = find_tool("codesign")
            for index, path in enumerate(sign_order(os.path.join(payload, app))):
                entitlements = extract_entitlements(
                    codesign,
                    path,
                    os.path.join(work, "entitlements-{}.plist".format(index)),
                )
                subprocess.run(
                    resign_argv(codesign, args.app_sign_identity, keychain, path, entitlements),
                    check=True,
                    env=signing_env(work),
                )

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
            env=signing_env(work) if keychain else None,
        )

        if created_keychain:
            subprocess.run([security, "delete-keychain", keychain], check=False)

        print("Packaged %s" % app)


if __name__ == "__main__":
    main()
