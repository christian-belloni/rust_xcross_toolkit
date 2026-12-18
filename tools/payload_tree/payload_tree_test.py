import os
import tempfile
import unittest

from tools.payload_tree.payload_tree import copy


class CopyTest(unittest.TestCase):
    def test_materializes_absolute_symlinks(self):
        with tempfile.TemporaryDirectory() as directory:
            source = os.path.join(directory, "src")
            os.makedirs(source)
            with open(os.path.join(source, "real.txt"), "w") as f:
                f.write("content")
            # What a sandbox does to input files.
            os.symlink(
                os.path.join(source, "real.txt"),
                os.path.join(source, "linked.txt"),
            )

            destination = os.path.join(directory, "dst")
            copy(source, destination)

            copied = os.path.join(destination, "linked.txt")
            self.assertFalse(os.path.islink(copied))
            with open(copied) as f:
                self.assertEqual(f.read(), "content")

    def test_preserves_relative_symlinks(self):
        with tempfile.TemporaryDirectory() as directory:
            source = os.path.join(directory, "src")
            os.makedirs(os.path.join(source, "Versions", "A"))
            with open(os.path.join(source, "Versions", "A", "lib"), "w") as f:
                f.write("x")
            os.symlink("A", os.path.join(source, "Versions", "Current"))

            destination = os.path.join(directory, "dst")
            copy(source, destination)

            link = os.path.join(destination, "Versions", "Current")
            self.assertTrue(os.path.islink(link))
            self.assertEqual(os.readlink(link), "A")

    def test_makes_copies_writable(self):
        with tempfile.TemporaryDirectory() as directory:
            source = os.path.join(directory, "src")
            os.makedirs(source)
            path = os.path.join(source, "file")
            with open(path, "w") as f:
                f.write("x")
            os.chmod(path, 0o444)

            destination = os.path.join(directory, "dst")
            copy(source, destination)

            self.assertTrue(os.access(os.path.join(destination, "file"), os.W_OK))


if __name__ == "__main__":
    unittest.main()
