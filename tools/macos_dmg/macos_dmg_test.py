import os
import tempfile
import unittest
import zipfile

from tools.macos_dmg.macos_dmg import prepare


class PrepareTest(unittest.TestCase):
    def test_stages_app_and_link(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = os.path.join(directory, "app.zip")
            with zipfile.ZipFile(archive, "w") as bundle:
                bundle.writestr("Hello.app/Contents/Info.plist", b"x")
                binary = zipfile.ZipInfo("Hello.app/Contents/MacOS/Hello")
                binary.external_attr = 0o100755 << 16
                bundle.writestr(binary, b"#!/bin/sh\n")

            staging = os.path.join(directory, "staging")
            os.makedirs(staging)
            self.assertEqual(prepare(archive, staging), "Hello.app")
            self.assertTrue(os.path.isdir(os.path.join(staging, "Hello.app")))
            self.assertTrue(
                os.access(os.path.join(staging, "Hello.app/Contents/MacOS/Hello"), os.X_OK)
            )
            self.assertEqual(os.readlink(os.path.join(staging, "Applications")), "/Applications")


if __name__ == "__main__":
    unittest.main()
