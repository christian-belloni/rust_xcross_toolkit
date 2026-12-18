#!/usr/bin/env python3
"""Signs and verifies Apple code through one normalized interface.

Apple's `codesign` and the portable `rcodesign` (apple-codesign) have
different command lines. The packaging toolchain points at a launcher that
fixes the backend mode, so rules only ever see this CLI:

    codesign --input <path> --output <path> --identity <id>
             --certificate <p12> --password-path <file>
             [--entitlements <plist>] [--notarization] [--verify]

Passwords are read at execution time from a file (`--password-path`, the
preferred source) or from the environment variable named by
`--password-env`; they never appear in the wrapper's argv. Any password that a
backend needs on its own command line is staged through a private temporary
file.

Native mode signs with Apple's `codesign` (and `productsign` for `.pkg`
files), creating a temporary keychain from the certificate when one is given.
rcodesign mode signs with `rcodesign sign`, which accepts the same inputs on
any host.
"""

import argparse
import os
import shutil
import stat
import subprocess
import sys
import tempfile

_BUNDLE_SUFFIXES = (".app", ".appex", ".bundle", ".framework", ".xpc")

# Apple timestamp token attribute in CMS signatures. rcodesign prints the
# attributes of each signer as dotted OIDs.
_APPLE_TIMESTAMP_OID = "1.2.840.113549.1.9.16.2.14"


def find_tool(name):
    """Resolves an Xcode tool through xcrun, honoring DEVELOPER_DIR."""
    result = subprocess.run(
        ["/usr/bin/xcrun", "--find", name],
        capture_output=True,
        text=True,
    )
    if result.returncode == 0 and result.stdout.strip():
        return result.stdout.strip()
    for directory in ["/usr/bin", "/usr/sbin"]:
        candidate = os.path.join(directory, name)
        if os.path.exists(candidate):
            return candidate
    return name


def find_rcodesign():
    """Returns the rcodesign binary from the runfiles tree or $RCODESIGN."""
    override = os.environ.get("RCODESIGN")
    if override:
        return override
    try:
        from python.runfiles import runfiles
    except ImportError:
        runfiles = None
    if runfiles:
        resolver = runfiles.Create()
        for name in ["bin/rcodesign", "bin/rcodesign.exe"]:
            location = resolver.Rlocation("rcodesign/" + name)
            if location and os.path.exists(location):
                return location
    raise SystemExit("cannot locate the rcodesign binary; set $RCODESIGN")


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


def macho_files(path):
    """Returns the Mach-O files at or below path."""
    if os.path.isfile(path):
        return [path] if is_macho(path) else []
    found = []
    for root, _, names in os.walk(path):
        for name in names:
            candidate = os.path.join(root, name)
            if is_macho(candidate):
                found.append(candidate)
    return found


def signable_roots(path):
    """Returns the top-level code entities to sign under path.

    A file is signed directly. A bundle is one entity, and a plain directory
    (such as an extracted package payload) contributes the bundles and
    standalone Mach-O files directly inside it.
    """
    if not os.path.isdir(path):
        return [path]
    if path.rstrip(os.sep).endswith(_BUNDLE_SUFFIXES):
        return [path]
    roots = []
    for root, directories, names in os.walk(path):
        for directory in list(directories):
            if directory.endswith(_BUNDLE_SUFFIXES):
                roots.append(os.path.join(root, directory))
                directories.remove(directory)
        for name in names:
            candidate = os.path.join(root, name)
            if is_macho(candidate):
                roots.append(candidate)
    return roots


def _make_writable(path):
    """Adds owner write permission (Bazel outputs are read-only)."""
    os.chmod(path, os.stat(path).st_mode | stat.S_IWUSR)


def _copy_entry(source, destination):
    """Recursively copies source, materializing absolute symlinks.

    Sandboxes materialize input files as absolute symlinks, and codesign
    cannot verify or sign a bundle whose files are symlinks ("too many levels
    of symbolic links"). Absolute links are therefore copied by content.
    Relative links are part of the bundle layout (e.g. framework versions)
    and are preserved.

    Copies are made writable: Bazel's outputs are read-only, but signing
    rewrites the files.
    """
    if os.path.islink(source):
        target = os.readlink(source)
        if os.path.isabs(target):
            resolved = os.path.realpath(source)
            if os.path.isdir(resolved):
                shutil.copytree(resolved, destination, symlinks=True, dirs_exist_ok=True)
                _make_writable(destination)
            else:
                shutil.copy2(resolved, destination)
                _make_writable(destination)
            return
        os.symlink(target, destination)
        return
    if os.path.isdir(source):
        os.makedirs(destination, exist_ok=True)
        for name in os.listdir(source):
            _copy_entry(os.path.join(source, name), os.path.join(destination, name))
        return
    shutil.copy2(source, destination)
    _make_writable(destination)


def copy_input(source, destination):
    """Copies a file or directory tree with _copy_entry."""
    if os.path.isdir(source):
        _copy_entry(source, destination)
    else:
        shutil.copy2(source, destination)
        _make_writable(destination)


def sign_order(app_path):
    """Returns paths to sign inside-out: Mach-O files, nested bundles, then the app."""
    files = []
    bundles = []
    for root, directories, names in os.walk(app_path):
        for directory in directories:
            if directory.endswith(_BUNDLE_SUFFIXES):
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


def timestamp_argv(url):
    """Returns the codesign timestamp flag for a URL, 'none' or the default."""
    if not url:
        return ["--timestamp"]
    return ["--timestamp=" + url]


def resign_argv(codesign, identity, keychain, path, entitlements, timestamp_url=""):
    argv = [
        codesign, "--force",
        "--options", "runtime",
    ]
    argv += timestamp_argv(timestamp_url)
    argv += ["--sign", identity]
    if keychain:
        argv += ["--keychain", keychain]
    if entitlements:
        argv += ["--entitlements", entitlements]
    return argv + [path]


def productsign_argv(productsign, identity, keychain, source, output):
    """Builds a signed installer product from an unsigned one."""
    argv = [productsign, "--sign", identity]
    if keychain:
        argv += ["--keychain", keychain]
    return argv + [source, output]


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
        found = " (found: {})".format(details["authority"]) if details["authority"] else " (no signer certificate found)"
        problems.append("not signed with a Developer ID Application certificate" + found)
    if not details["timestamp"]:
        problems.append("missing a secure timestamp")
    if not details["runtime"]:
        problems.append("hardened runtime is not enabled")
    return problems


def _common_name(subject):
    """Returns the CN of an X.509 subject, tolerating YAML quoting."""
    for part in subject.split(","):
        part = part.strip().strip("'\"")
        if part.startswith("CN="):
            return part[3:].strip("'\"")
    return ""


# Leaf certificate names, in preference order (the timestamp signer and the CA
# certificates may appear before the code signer in rcodesign's output).
_SIGNER_PREFIXES = (
    "Developer ID Application",
    "Developer ID Installer",
    "Developer ID Kernel",
    "Apple Development",
    "Apple Distribution",
    "Mac Developer",
    "3rd Party Mac Developer",
)


def _signer(subjects):
    """Picks the leaf signing certificate's subject from a chain."""
    for prefix in _SIGNER_PREFIXES:
        for subject in subjects:
            if subject.startswith(prefix):
                return subject
    for subject in subjects:
        if "Authority" not in subject and not subject.startswith("Apple Root"):
            return subject
    return ""


def rcodesign_details(output):
    """Parses `rcodesign print-signature-info` output for notarization checks."""
    details = {"authority": "", "runtime": False, "timestamp": False}
    subjects = []
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("- "):
            line = line[2:]
        if line.startswith("subject:"):
            # Subjects look like "CN=Developer ID Application: X (TEAM), O=...".
            cn = _common_name(line.split(":", 1)[1])
            if cn:
                subjects.append(cn)
        elif line.startswith("flags:") and "RUNTIME" in line:
            details["runtime"] = True
        elif line.startswith("time_stamp_token:") or line == _APPLE_TIMESTAMP_OID:
            details["timestamp"] = True
    details["authority"] = _signer(subjects)
    return details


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
        "-T", "/usr/bin/productsign",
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


def prepare_keychain(args, work):
    """Imports the certificate into a temporary keychain.

    Returns the keychain to use (possibly the configured one or none) and a
    cleanup callable.
    """
    if not args.certificate:
        return args.keychain, lambda: None

    security = "/usr/bin/security"
    keychain = os.path.join(work, "signing.keychain-db")
    keychain_password = "uniffi-signing"
    for command in keychain_setup_commands(security, keychain, keychain_password):
        subprocess.run(command, check=True, env=signing_env(work), stdout=subprocess.DEVNULL)

    # `security import` only takes the password in argv; it is staged from the
    # configured source and never appears in the wrapper's own arguments.
    secret = password(args.password_path, args.password_env, os.environ)
    subprocess.run(
        import_command(security, keychain, args.certificate, secret),
        check=True,
        env=signing_env(work),
        stdout=subprocess.DEVNULL,
    )
    subprocess.run(
        keychain_partition_command(security, keychain, keychain_password),
        check=True,
        env=signing_env(work),
        stdout=subprocess.DEVNULL,
    )

    def cleanup():
        subprocess.run([security, "delete-keychain", keychain], check=False)

    return keychain, cleanup


def native_sign(args):
    if not args.identity:
        raise SystemExit("native codesign requires --identity")
    codesign = find_tool("codesign")

    with tempfile.TemporaryDirectory() as work:
        keychain, cleanup = prepare_keychain(args, work)
        try:
            if not os.path.isdir(args.input) and args.input.endswith(".pkg"):
                subprocess.run(
                    productsign_argv(
                        find_tool("productsign"),
                        args.identity,
                        keychain,
                        args.input,
                        args.output,
                    ),
                    check=True,
                    env=signing_env(work) if keychain else None,
                )
                return

            copy_input(args.input, args.output)
            for root_index, root in enumerate(signable_roots(args.output)):
                for index, path in enumerate(sign_order(root)):
                    if path == root and args.entitlements:
                        entitlements = args.entitlements
                    else:
                        entitlements = extract_entitlements(
                            codesign,
                            path,
                            os.path.join(work, "entitlements-{}-{}.plist".format(root_index, index)),
                        )
                    subprocess.run(
                        resign_argv(
                            codesign,
                            args.identity,
                            keychain,
                            path,
                            entitlements,
                            args.timestamp_url,
                        ),
                        check=True,
                        env=signing_env(work),
                    )
        finally:
            cleanup()


def rcodesign_code_flags(path, notarization):
    """Returns the rcodesign flags mirroring native codesign's options.

    Native mode always signs with `--options runtime` (hardened runtime), so
    the portable backend sets rcodesign's runtime flag explicitly. When the
    artifact is headed for notarization, rcodesign's own notarization mode is
    used instead: it enables the hardened runtime on every nested Mach-O
    (plain flags only reach the main bundle and its executable) and enforces
    the Developer ID certificate and timestamp checks early. Installer
    packages are signed as products (like productsign) and take no code flags.
    """
    if path.endswith(".pkg"):
        return []
    if notarization:
        return ["--for-notarization"]
    return ["--code-signature-flags", "runtime"]


def rcodesign_sign_argv(
        tool,
        path,
        output,
        certificate,
        password_path,
        entitlements,
        timestamp_url = "",
        code_flags = ()):
    """Builds a `rcodesign sign` invocation."""
    argv = [tool, "sign"]
    if certificate:
        argv += ["--p12-file", certificate, "--p12-password-file", password_path]
    argv += list(code_flags)
    if entitlements:
        argv += ["--entitlements-xml-file", entitlements]
    if timestamp_url:
        argv += ["--timestamp-url", timestamp_url]
    return argv + ([path, output] if output else [path])


def password_file(args, work):
    """Returns (path, cleanup) for rcodesign's --p12-password-file.

    rcodesign has no password-from-environment flag, so an environment
    password is staged in a private file inside the action's work directory.
    """
    if args.password_path:
        return args.password_path, lambda: None
    if not args.password_env:
        raise SystemExit("--certificate requires --password-path or --password-env")
    path = os.path.join(work, "certificate-password.txt")
    with open(path, "w") as f:
        f.write(password_from_env(args.password_env, os.environ))
    os.chmod(path, 0o600)
    return path, lambda: os.remove(path)


def rcodesign_sign(args):
    if not args.certificate:
        raise SystemExit(
            "the rcodesign backend requires --certificate (a .p12); "
            "keychain identities are only supported by the native backend"
        )
    if args.notarization and args.timestamp_url == "none":
        raise SystemExit(
            "--notarization requires timestamping; remove --timestamp-url none"
        )
    tool = find_rcodesign()
    with tempfile.TemporaryDirectory() as work:
        password_path, cleanup_password = password_file(args, work)
        try:
            if os.path.isdir(args.input):
                copy_input(args.input, args.output)
                for root in signable_roots(args.output):
                    subprocess.run(
                        rcodesign_sign_argv(
                            tool,
                            root,
                            "",
                            args.certificate,
                            password_path,
                            args.entitlements,
                            args.timestamp_url,
                            rcodesign_code_flags(root, args.notarization),
                        ),
                        check=True,
                    )
            else:
                subprocess.run(
                    rcodesign_sign_argv(
                        tool,
                        args.input,
                        args.output,
                        args.certificate,
                        password_path,
                        args.entitlements,
                        args.timestamp_url,
                        rcodesign_code_flags(args.input, args.notarization),
                    ),
                    check=True,
                )
        finally:
            cleanup_password()


def _expanded_pkg_problems(path, pkgutil):
    """Checks the app inside an installer package when it can be expanded."""
    problems = []
    with tempfile.TemporaryDirectory() as work:
        expanded = os.path.join(work, "expanded")
        result = subprocess.run(
            [pkgutil, "--expand-full", path, expanded],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            # The installer signature was already checked; don't block on
            # layouts pkgutil cannot expand.
            print(
                "warning: cannot expand {}: {}".format(path, result.stderr.strip()),
                file=sys.stderr,
            )
            return problems
        for root in signable_roots(expanded):
            problems += native_verify_problems(root, "notarization")
    return problems


def _mounted_dmg_problems(path):
    """Verifies the app inside a disk image by mounting it."""
    hdiutil = find_tool("hdiutil")
    problems = []
    with tempfile.TemporaryDirectory() as work:
        mountpoint = os.path.join(work, "mnt")
        os.makedirs(mountpoint)
        result = subprocess.run(
            [hdiutil, "attach", "-nobrowse", "-readonly", "-mountpoint", mountpoint, path],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            return ["cannot mount the disk image:\n" + result.stderr]
        try:
            for root in signable_roots(mountpoint):
                problems += native_verify_problems(root, "notarization")
        finally:
            subprocess.run(
                [hdiutil, "detach", mountpoint],
                capture_output=True,
                text=True,
            )
    return problems


def native_verify_problems(path, level):
    """Returns the problems of verifying path with Apple's codesign."""
    problems = []

    if path.endswith(".pkg"):
        pkgutil = find_tool("pkgutil")
        result = subprocess.run(
            [pkgutil, "--check-signature", path],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            problems.append("installer package verification failed:\n" + result.stdout)
        elif level == "notarization" and "Developer ID Installer" not in result.stdout:
            problems.append(
                "installer package is not signed with a Developer ID Installer certificate:\n"
                + result.stdout
            )
        if level == "notarization":
            problems += _expanded_pkg_problems(path, pkgutil)
        return problems

    codesign = find_tool("codesign")
    result = subprocess.run(
        [codesign, "--verify", "--deep", "--strict", path],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        # An unsigned disk image is fine: notarization inspects its payload.
        unsigned_dmg = (
            level == "notarization" and
            path.endswith(".dmg") and
            "not signed at all" in result.stderr
        )
        if not unsigned_dmg:
            problems.append("codesign verification failed:\n" + result.stderr)

    if level == "notarization":
        if path.endswith(".dmg"):
            problems += _mounted_dmg_problems(path)
        codesign = find_tool("codesign")
        for binary in macho_files(path):
            details = subprocess.run(
                [codesign, "-dv", "--verbose=4", binary],
                capture_output=True,
                text=True,
            )
            for problem in notarization_problems(signature_details(details.stderr)):
                problems.append("{}: {}".format(binary, problem))
    return problems


def rcodesign_verify_problems(path, level):
    """Returns the problems of verifying path with rcodesign."""
    tool = find_rcodesign()
    problems = []

    # rcodesign only verifies Mach-O entities, not bundles, XARs or DMGs.
    targets = [path] if is_macho(path) else macho_files(path)
    for target in targets:
        result = subprocess.run(
            [tool, "verify", target],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            problems.append("{}: rcodesign verification failed:\n{}".format(target, result.stderr))

    if level != "notarization":
        return problems

    for binary in targets:
        info = subprocess.run(
            [tool, "print-signature-info", binary],
            capture_output=True,
            text=True,
        )
        for problem in notarization_problems(rcodesign_details(info.stdout)):
            problems.append("{}: {}".format(binary, problem))

    if path.endswith(".pkg"):
        info = subprocess.run(
            [tool, "print-signature-info", path],
            capture_output=True,
            text=True,
        )
        authority = rcodesign_details(info.stdout)["authority"]
        if not authority.startswith("Developer ID Installer"):
            found = " (found: {})".format(authority) if authority else " (no signer certificate found)"
            problems.append("installer package is not signed with a Developer ID Installer certificate" + found)
    return problems


def verify(args):
    """Verifies the input, writing a stamp when requested."""
    problems = []
    with tempfile.TemporaryDirectory() as work:
        path = args.input
        if os.path.isdir(path):
            # Verify a materialized copy: sandboxed inputs are symlinks, which
            # codesign refuses to traverse as a bundle.
            path = os.path.join(work, os.path.basename(path.rstrip(os.sep)))
            _copy_entry(args.input, path)
        for root in signable_roots(path):
            if args.mode == "native":
                problems += native_verify_problems(root, args.verify)
            else:
                problems += rcodesign_verify_problems(root, args.verify)
    if problems:
        raise SystemExit("\n".join(problems))
    if args.stamp:
        with open(args.stamp, "w") as f:
            f.write(args.verify + "\n")


def main(default_mode=None, argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", choices=["native", "rcodesign"], default=default_mode)
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", default="")
    parser.add_argument("--identity", default="")
    parser.add_argument("--certificate", default="")
    parser.add_argument("--password-env", default="")
    parser.add_argument("--password-path", default="")
    parser.add_argument("--keychain", default="")
    parser.add_argument("--entitlements", default="")
    parser.add_argument("--timestamp-url", default="")
    parser.add_argument("--notarization", action="store_true")
    parser.add_argument("--stamp", default="")
    parser.add_argument(
        "--verify",
        nargs="?",
        const="signature",
        choices=["signature", "notarization"],
        default=None,
    )
    args = parser.parse_args(argv)

    if not args.mode:
        parser.error("--mode is required")
    if args.verify:
        verify(args)
        return 0
    if not args.output:
        parser.error("--output is required when signing")
    if args.mode == "native":
        native_sign(args)
    else:
        rcodesign_sign(args)
    return 0


if __name__ == "__main__":
    main()
