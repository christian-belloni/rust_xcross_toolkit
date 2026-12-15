import unittest

from tools.notarytool.notarize import (
    notarization_result,
    notarytool_argv,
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
                "--wait",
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


if __name__ == "__main__":
    unittest.main()
