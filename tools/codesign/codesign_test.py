import os
import tempfile
import unittest

from tools.codesign.codesign import (
    import_command,
    keychain_partition_command,
    keychain_setup_commands,
    notarization_problems,
    password,
    password_from_env,
    productsign_argv,
    rcodesign_code_flags,
    rcodesign_details,
    rcodesign_sign_argv,
    resign_argv,
    sign_order,
    signable_roots,
    signature_details,
    timestamp_argv,
)


class SignableRootsTest(unittest.TestCase):
    def test_file_is_signed_directly(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "app.pkg")
            with open(path, "wb") as f:
                f.write(b"pkg")
            self.assertEqual(signable_roots(path), [path])

    def test_bundle_is_one_entity(self):
        with tempfile.TemporaryDirectory() as directory:
            app = os.path.join(directory, "Hello.app")
            os.makedirs(app)
            self.assertEqual(signable_roots(app), [app])

    def test_payload_directory_contributes_top_level_bundles(self):
        with tempfile.TemporaryDirectory() as directory:
            payload = os.path.join(directory, "payload")
            app = os.path.join(payload, "Hello.app")
            nested = os.path.join(app, "Contents", "Frameworks", "F.framework")
            os.makedirs(nested)
            self.assertEqual(signable_roots(payload), [app])


class SignOrderTest(unittest.TestCase):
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


class NativeArgvTest(unittest.TestCase):
    def test_timestamp(self):
        self.assertEqual(timestamp_argv(""), ["--timestamp"])
        self.assertEqual(timestamp_argv("none"), ["--timestamp=none"])
        self.assertEqual(
            timestamp_argv("http://timestamp.example.com"),
            ["--timestamp=http://timestamp.example.com"],
        )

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
        self.assertIn(
            "--timestamp=none",
            resign_argv("/usr/bin/codesign", "id", "", "App.app", "", "none"),
        )

    def test_productsign(self):
        self.assertEqual(
            productsign_argv("/usr/bin/productsign", "Developer ID Installer", "", "in.pkg", "out.pkg"),
            ["/usr/bin/productsign", "--sign", "Developer ID Installer", "in.pkg", "out.pkg"],
        )
        self.assertIn(
            "--keychain",
            productsign_argv("/usr/bin/productsign", "id", "k", "in.pkg", "out.pkg"),
        )


class RcodesignArgvTest(unittest.TestCase):
    def test_sign_file_to_output(self):
        self.assertEqual(
            rcodesign_sign_argv("rcodesign", "App.app", "out/App.app", "cert.p12", "pw", ""),
            [
                "rcodesign", "sign",
                "--p12-file", "cert.p12",
                "--p12-password-file", "pw",
                "App.app", "out/App.app",
            ],
        )

    def test_sign_bundle_in_place(self):
        self.assertEqual(
            rcodesign_sign_argv("rcodesign", "App.app", "", "", "", ""),
            ["rcodesign", "sign", "App.app"],
        )

    def test_entitlements_and_timestamp(self):
        argv = rcodesign_sign_argv("rcodesign", "in", "out", "", "", "e.plist", "none")
        self.assertIn("--entitlements-xml-file", argv)
        self.assertIn("--timestamp-url", argv)
        self.assertEqual(argv[-1], "out")

    def test_code_flags(self):
        # Installer packages are product-signed, like productsign.
        self.assertEqual(rcodesign_code_flags("App.pkg", True), [])
        self.assertEqual(rcodesign_code_flags("App.pkg", False), [])
        # The runtime flag mirrors codesign --options runtime.
        self.assertEqual(
            rcodesign_code_flags("App.app", False),
            ["--code-signature-flags", "runtime"],
        )
        # Notarization mode hardens every nested Mach-O.
        self.assertEqual(rcodesign_code_flags("App.app", True), ["--for-notarization"])


class PasswordTest(unittest.TestCase):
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


class KeychainCommandsTest(unittest.TestCase):
    def test_keychain_commands(self):
        setup = keychain_setup_commands("/usr/bin/security", "k.keychain-db", "kp")
        self.assertEqual(
            setup[0],
            ["/usr/bin/security", "create-keychain", "-p", "kp", "k.keychain-db"],
        )
        self.assertEqual(setup[2][:3], ["/usr/bin/security", "unlock-keychain", "-p"])

        command = import_command("/usr/bin/security", "k.keychain-db", "cert.p12", "cert-password")
        self.assertEqual(command[:2], ["/usr/bin/security", "import"])
        self.assertIn("cert.p12", command)
        self.assertIn("-T", command)

        self.assertEqual(
            keychain_partition_command("/usr/bin/security", "k.keychain-db", "kp"),
            [
                "/usr/bin/security", "set-key-partition-list",
                "-S", "apple-tool:,apple:",
                "-k", "kp", "k.keychain-db",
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

    def test_rcodesign_details(self):
        details = rcodesign_details(
            "          flags: CodeSignatureFlags(RUNTIME)\n"
            "            attributes:\n"
            "            - 1.2.840.113549.1.9.3\n"
            "            time_stamp_token:\n"
            "              - subject: CN=Timestamp Signer ST01, O=Apple Inc., C=US\n"
            "          certificates:\n"
            "          - subject: CN=Developer ID Certification Authority, OU=Apple\n"
            "          - subject: 'CN=Developer ID Application: Example (TEAM), O=Example'\n"
        )
        self.assertTrue(details["runtime"])
        self.assertTrue(details["timestamp"])
        self.assertEqual(details["authority"], "Developer ID Application: Example (TEAM)")
        self.assertEqual(notarization_problems(details), [])

    def test_rcodesign_details_installer(self):
        details = rcodesign_details(
            "          - subject: 'CN=Developer ID Installer: Example (TEAM), O=Example'\n"
        )
        self.assertEqual(details["authority"], "Developer ID Installer: Example (TEAM)")

    def test_rcodesign_details_missing_everything(self):
        details = rcodesign_details("          flags: CodeSignatureFlags(0x0)\n")
        self.assertFalse(details["adhoc"])
        self.assertFalse(details["runtime"])
        self.assertFalse(details["timestamp"])
        self.assertEqual(details["authority"], "")

    def test_rcodesign_details_adhoc(self):
        details = rcodesign_details("          flags: CodeSignatureFlags(ADHOC)\n")
        self.assertTrue(details["adhoc"])


if __name__ == "__main__":
    unittest.main()
