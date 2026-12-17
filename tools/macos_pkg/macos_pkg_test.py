import os
import plistlib
import sys
import tempfile
import unittest
import zipfile

from tools.macos_pkg.macos_pkg import (
    bundle_metadata,
    extract,
    find_app,
    find_tool,
    import_command,
    is_macho,
    keychain_partition_command,
    keychain_setup_commands,
    notarization_problems,
    password,
    password_from_env,
    productbuild_argv,
    resign_argv,
    sign_order,
    signature_details,
)


class ExtractTest(unittest.TestCase):
    def test_preserves_modes_and_symlinks(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = os.path.join(directory, "app.zip")
            with zipfile.ZipFile(archive, "w") as bundle:
                binary = zipfile.ZipInfo("Hello.app/Contents/MacOS/Hello")
                binary.external_attr = 0o100755 << 16
                bundle.writestr(binary, b"#!/bin/sh\n")

                link = zipfile.ZipInfo("Hello.app/Contents/MacOS/Current")
                link.external_attr = 0o120777 << 16
                bundle.writestr(link, b"Hello")

            destination = os.path.join(directory, "out")
            os.makedirs(destination)
            self.assertEqual(extract(archive, destination), "Hello.app")

            extracted = os.path.join(destination, "Hello.app/Contents/MacOS/Hello")
            self.assertTrue(os.access(extracted, os.X_OK), extracted)

            current = os.path.join(destination, "Hello.app/Contents/MacOS/Current")
            self.assertTrue(os.path.islink(current), current)
            self.assertEqual(os.readlink(current), "Hello")


class FindAppTest(unittest.TestCase):
    def test_found(self):
        self.assertEqual(find_app(["Hello.app/Contents/Info.plist"]), "Hello.app")

    def test_missing(self):
        with self.assertRaises(ValueError):
            find_app(["readme.txt"])


class FindToolTest(unittest.TestCase):
    @unittest.skipUnless(sys.platform == "darwin", "xcrun is macOS-only")
    def test_resolves_pkgbuild(self):
        self.assertTrue(os.path.isabs(find_tool("pkgbuild")))


class BundleMetadataTest(unittest.TestCase):
    def test_reads_identifier_and_version(self):
        with tempfile.TemporaryDirectory() as directory:
            contents = os.path.join(directory, "Hello.app", "Contents")
            os.makedirs(contents)
            with open(os.path.join(contents, "Info.plist"), "wb") as f:
                plistlib.dump(
                    {
                        "CFBundleIdentifier": "com.example.hello",
                        "CFBundleShortVersionString": "1.2.3",
                        "CFBundleVersion": "42",
                    },
                    f,
                )
            self.assertEqual(
                bundle_metadata(os.path.join(directory, "Hello.app")),
                ("com.example.hello", "1.2.3"),
            )


class SigningCommandsTest(unittest.TestCase):
    def test_password_from_env(self):
        self.assertEqual(password_from_env("", {}), "")
        self.assertEqual(password_from_env("PW", {"PW": "secret"}), "secret")
        with self.assertRaises(SystemExit):
            password_from_env("MISSING", {})

    def test_password_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "pw")
            with open(path, "w") as f:
                f.write("secret\n")
            self.assertEqual(password(path, "MISSING", {}), "secret")

    def test_password_falls_back_to_env(self):
        self.assertEqual(password("", "PW", {"PW": "secret"}), "secret")

    def test_keychain_commands(self):
        setup = keychain_setup_commands("/usr/bin/security", "k.keychain-db", "kp")
        self.assertEqual(
            setup[0],
            ["/usr/bin/security", "create-keychain", "-p", "kp", "k.keychain-db"],
        )
        self.assertEqual(setup[2][:3], ["/usr/bin/security", "unlock-keychain", "-p"])

        command = import_command("/usr/bin/security", "k.keychain-db", "cert.pfx", "cert-password")
        self.assertEqual(command[:2], ["/usr/bin/security", "import"])
        self.assertIn("cert.pfx", command)
        self.assertIn("cert-password", command)
        self.assertIn("-T", command)

        self.assertEqual(
            keychain_partition_command("/usr/bin/security", "k.keychain-db", "kp"),
            [
                "/usr/bin/security", "set-key-partition-list",
                "-S", "apple-tool:,apple:",
                "-k", "kp", "k.keychain-db",
            ],
        )

    def test_productbuild(self):
        self.assertEqual(
            productbuild_argv("/usr/bin/productbuild", "in.pkg", "out.pkg", "", ""),
            ["/usr/bin/productbuild", "--package", "in.pkg", "out.pkg"],
        )
        self.assertEqual(
            productbuild_argv("/usr/bin/productbuild", "in.pkg", "out.pkg", "Developer ID Installer", "k"),
            [
                "/usr/bin/productbuild", "--package", "in.pkg",
                "--sign", "Developer ID Installer",
                "--keychain", "k",
                "out.pkg",
            ],
        )


class SignatureDetailsTest(unittest.TestCase):
    def test_parses_developer_id(self):
        details = signature_details(
            "Authority=Developer ID Application: Example\n"
            "Timestamp=Dec 16, 2026\n"
            "Runtime Version=15.0\n"
        )
        self.assertEqual(details["authority"], "Developer ID Application: Example")
        self.assertEqual(details["timestamp"], "Dec 16, 2026")
        self.assertTrue(details["runtime"])
        self.assertEqual(notarization_problems(details), [])

    def test_reports_problems(self):
        problems = notarization_problems(signature_details("Authority=Apple Development: x\n"))
        self.assertEqual(len(problems), 3)

    def test_is_macho(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "bin")
            with open(path, "wb") as f:
                f.write(b"\xcf\xfa\xed\xfe")
            self.assertTrue(is_macho(path))
            with open(path, "wb") as f:
                f.write(b"#!/bin/sh\n")
            self.assertFalse(is_macho(path))


class ResignTest(unittest.TestCase):
    def test_resign_argv(self):
        self.assertEqual(
            resign_argv("/usr/bin/codesign", "Developer ID Application", "k", "App.app", ""),
            [
                "/usr/bin/codesign", "--force",
                "--options", "runtime",
                "--timestamp",
                "--sign", "Developer ID Application",
                "--keychain", "k",
                "App.app",
            ],
        )
        self.assertIn(
            "--entitlements",
            resign_argv("/usr/bin/codesign", "id", "", "App.app", "e.plist"),
        )

    def test_sign_order_is_inside_out(self):
        with tempfile.TemporaryDirectory() as directory:
            app = os.path.join(directory, "App.app")
            framework = os.path.join(app, "Contents", "Frameworks", "F.framework")
            extension = os.path.join(app, "Contents", "PlugIns", "Ext.appex")
            for path in [
                os.path.join(framework, "F"),
                os.path.join(extension, "Ext"),
                os.path.join(app, "Contents", "MacOS", "App"),
            ]:
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "wb") as f:
                    f.write(b"\xcf\xfa\xed\xfe")

            order = sign_order(app)
            self.assertEqual(order[-1], app)
            self.assertLess(order.index(os.path.join(framework, "F")), order.index(framework))
            self.assertLess(order.index(extension), order.index(app))


if __name__ == "__main__":
    unittest.main()
