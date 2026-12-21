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
    payload_app,
    productbuild_argv,
    work_directory,
)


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
            destination = os.path.join(directory, "payload")
            self.assertEqual(extract(app, destination), "Hello.app")
            self.assertTrue(
                os.path.isfile(os.path.join(destination, "Hello.app", "Contents", "MacOS", "Hello"))
            )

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


class PayloadAppTest(unittest.TestCase):
    def test_found(self):
        with tempfile.TemporaryDirectory() as directory:
            os.makedirs(os.path.join(directory, "Hello.app"))
            self.assertEqual(payload_app(directory), "Hello.app")

    def test_missing(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(SystemExit):
                payload_app(directory)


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


class ProductbuildTest(unittest.TestCase):
    def test_productbuild(self):
        self.assertEqual(
            productbuild_argv("/usr/bin/productbuild", "in.pkg", "out.pkg"),
            ["/usr/bin/productbuild", "--package", "in.pkg", "out.pkg"],
        )


if __name__ == "__main__":
    unittest.main()
