import os
import tempfile
import unittest

from tools.notarytool.notarize import (
    notarization_result,
    notarytool_argv,
    notarytool_info_argv,
    progress_line,
    resolved,
    stapler_argv,
)


class NotarizeTest(unittest.TestCase):
    def test_notarytool_argv(self):
        self.assertEqual(
            notarytool_argv("/usr/bin/notarytool", "app.pkg", "key.p8", "key-id", "issuer-id"),
            [
                "/usr/bin/notarytool", "submit", "app.pkg",
                "--key", "key.p8",
                "--key-id", "key-id",
                "--issuer", "issuer-id",
                "--output-format", "json",
            ],
        )

    def test_notarytool_argv_without_issuer(self):
        self.assertEqual(
            notarytool_argv("/usr/bin/notarytool", "app.pkg", "key.p8", "key-id", ""),
            [
                "/usr/bin/notarytool", "submit", "app.pkg",
                "--key", "key.p8",
                "--key-id", "key-id",
                "--output-format", "json",
            ],
        )

    def test_notarytool_info_argv(self):
        self.assertEqual(
            notarytool_info_argv("/usr/bin/notarytool", "submission-id", "key.p8", "key-id", "issuer-id"),
            [
                "/usr/bin/notarytool", "info", "submission-id",
                "--key", "key.p8",
                "--key-id", "key-id",
                "--issuer", "issuer-id",
                "--output-format", "json",
            ],
        )
        self.assertNotIn(
            "--issuer",
            notarytool_info_argv("/usr/bin/notarytool", "submission-id", "key.p8", "key-id", ""),
        )

    def test_notarytool_argv_keychain_profile(self):
        self.assertEqual(
            notarytool_argv("/usr/bin/notarytool", "app.pkg", "", "", "", "profile"),
            [
                "/usr/bin/notarytool", "submit", "app.pkg",
                "--keychain-profile", "profile",
                "--output-format", "json",
            ],
        )

    def test_stapler_argv(self):
        self.assertEqual(
            stapler_argv("/usr/bin/stapler", "staple", "app.pkg"),
            ["/usr/bin/stapler", "staple", "app.pkg"],
        )

    def test_result(self):
        self.assertEqual(
            notarization_result('{"status": "Accepted", "id": "abc"}'),
            ("Accepted", "abc"),
        )
        self.assertEqual(notarization_result("{}"), ("", ""))

    def test_progress_line(self):
        self.assertEqual(progress_line("abc", ""), "notarization abc: submitted")
        self.assertEqual(progress_line("abc", "In Progress"), "notarization abc: In Progress")

    @unittest.skipUnless(hasattr(os, "symlink"), "symlinks are required")
    def test_resolved_follows_symlinks(self):
        with tempfile.TemporaryDirectory() as directory:
            real = os.path.join(directory, "real.dmg")
            open(real, "w").close()
            link = os.path.join(directory, "link.dmg")
            os.symlink(real, link)
            self.assertEqual(resolved(link), os.path.realpath(real))


if __name__ == "__main__":
    unittest.main()
