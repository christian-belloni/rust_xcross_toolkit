import os
import tempfile
import unittest
import zipfile

from tools.macos_dmg.macos_dmg import extract, link_applications, stage, work_directory


class WorkDirectoryTest(unittest.TestCase):
    def test_cleans_the_declared_directory(self):
        with tempfile.TemporaryDirectory() as directory:
            work = os.path.join(directory, "work")
            with work_directory(work) as path:
                self.assertEqual(path, work)
                with open(os.path.join(work, "file"), "w") as f:
                    f.write("x")
            self.assertTrue(os.path.isdir(work))
            self.assertEqual(os.listdir(work), [])


class ExtractTest(unittest.TestCase):
    def test_extracts_a_directory_archive(self):
        with tempfile.TemporaryDirectory() as directory:
            app = os.path.join(directory, "Hello.app")
            os.makedirs(os.path.join(app, "Contents", "MacOS"))
            with open(os.path.join(app, "Contents", "MacOS", "Hello"), "wb") as f:
                f.write(b"binary")
            staging = os.path.join(directory, "staging")
            self.assertEqual(extract(app, staging), "Hello.app")
            self.assertTrue(
                os.path.isfile(os.path.join(staging, "Hello.app", "Contents", "MacOS", "Hello"))
            )

    def test_extracts_app(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = os.path.join(directory, "app.zip")
            with zipfile.ZipFile(archive, "w") as bundle:
                bundle.writestr("Hello.app/Contents/Info.plist", b"x")
                binary = zipfile.ZipInfo("Hello.app/Contents/MacOS/Hello")
                binary.external_attr = 0o100755 << 16
                bundle.writestr(binary, b"#!/bin/sh\n")

            staging = os.path.join(directory, "staging")
            os.makedirs(staging)
            self.assertEqual(extract(archive, staging), "Hello.app")
            self.assertTrue(os.path.isdir(os.path.join(staging, "Hello.app")))
            self.assertTrue(
                os.access(os.path.join(staging, "Hello.app/Contents/MacOS/Hello"), os.X_OK)
            )


class StageTest(unittest.TestCase):
    def test_stages_payload(self):
        with tempfile.TemporaryDirectory() as directory:
            payload = os.path.join(directory, "payload")
            os.makedirs(os.path.join(payload, "Hello.app", "Contents", "MacOS"))
            binary = os.path.join(payload, "Hello.app", "Contents", "MacOS", "Hello")
            with open(binary, "wb") as f:
                f.write(b"#!/bin/sh\n")
            os.chmod(binary, 0o755)

            staging = os.path.join(directory, "staging")
            os.makedirs(staging)
            self.assertEqual(stage(payload, staging), "Hello.app")
            self.assertTrue(
                os.access(os.path.join(staging, "Hello.app/Contents/MacOS/Hello"), os.X_OK)
            )


class ApplicationsLinkTest(unittest.TestCase):
    def test_links_applications(self):
        with tempfile.TemporaryDirectory() as directory:
            link_applications(directory)
            self.assertEqual(os.readlink(os.path.join(directory, "Applications")), "/Applications")


if __name__ == "__main__":
    unittest.main()
