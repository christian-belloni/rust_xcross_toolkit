import os
import sys
import unittest

from tools.macos_pkg.macos_pkg import (
    find_app,
    find_tool,
    import_commands,
    productsign_argv,
)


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


class SigningCommandsTest(unittest.TestCase):
    def test_import_commands(self):
        commands = import_commands(
            "/usr/bin/security",
            "signing.keychain-db",
            "keychain-password",
            "cert.pfx",
            "cert-password",
        )
        self.assertEqual(
            commands[0],
            ["/usr/bin/security", "create-keychain", "-p", "keychain-password", "signing.keychain-db"],
        )
        self.assertEqual(commands[3][:2], ["/usr/bin/security", "import"])
        self.assertIn("cert.pfx", commands[3])
        self.assertIn("cert-password", commands[3])
        self.assertIn("-T", commands[3])
        self.assertEqual(commands[4][:4], ["/usr/bin/security", "set-key-partition-list", "-S", "apple-tool:,apple:"])

    def test_productsign(self):
        self.assertEqual(
            productsign_argv("/usr/bin/productsign", "Developer ID Installer", "k", "in.pkg", "out.pkg"),
            [
                "/usr/bin/productsign", "--sign", "Developer ID Installer",
                "--keychain", "k", "in.pkg", "out.pkg",
            ],
        )


if __name__ == "__main__":
    unittest.main()
