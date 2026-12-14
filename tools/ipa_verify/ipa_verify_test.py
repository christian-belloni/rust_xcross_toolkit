import os
import tempfile
import unittest
import zipfile

from tools.ipa_verify.ipa_verify import verify


def _ipa(path, entries):
    with zipfile.ZipFile(path, "w") as archive:
        for entry in entries:
            archive.writestr(entry, b"x")


class VerifyTest(unittest.TestCase):
    def test_valid(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "app.ipa")
            _ipa(path, ["Payload/Hello.app/Info.plist", "Payload/Hello.app/Hello"])
            self.assertEqual(verify(path), "Hello.app")

    def test_missing_app(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "app.ipa")
            _ipa(path, ["not-an-ipa.txt"])
            with self.assertRaises(ValueError):
                verify(path)

    def test_missing_info_plist(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "app.ipa")
            _ipa(path, ["Payload/Hello.app/Hello"])
            with self.assertRaises(ValueError):
                verify(path)


if __name__ == "__main__":
    unittest.main()
