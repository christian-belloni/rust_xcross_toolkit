import os
import shutil
import subprocess
import tempfile
import unittest

from ci.binaries_changed import changed

GIT = shutil.which("git")


@unittest.skipUnless(GIT, "git is required")
class BinariesChangedTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.git("init", "-q")
        self.git("config", "user.email", "test@example.com")
        self.git("config", "user.name", "Test")

    def tearDown(self):
        shutil.rmtree(self.dir)

    def git(self, *args):
        subprocess.run([GIT, *args], cwd=self.dir, check=True, capture_output=True)

    def write(self, path, content):
        full = os.path.join(self.dir, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "a") as f:
            f.write(content)

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-qm", message)

    def test_rebuild_when_cargo_changes(self):
        self.write("tools/uniffi_bindgen/Cargo.toml", "one\n")
        self.commit("one")
        self.git("tag", "v1")

        self.write("tools/uniffi_bindgen/Cargo.toml", "two\n")
        self.commit("two")
        self.git("tag", "v2")

        self.assertTrue(changed("v1", "v2", self.dir))

    def test_rebuild_when_module_changes(self):
        self.write("MODULE.bazel", "one\n")
        self.commit("one")
        self.git("tag", "v1")

        self.write("MODULE.bazel", "two\n")
        self.commit("two")
        self.git("tag", "v2")

        self.assertTrue(changed("v1", "v2", self.dir))

    def test_no_rebuild_for_unrelated_change(self):
        self.write("tools/uniffi_bindgen/src/lib.rs", "one\n")
        self.commit("one")
        self.git("tag", "v1")

        self.write("README.md", "docs\n")
        self.commit("two")
        self.git("tag", "v2")

        self.assertFalse(changed("v1", "v2", self.dir))

    def test_rebuild_without_previous_tag(self):
        self.write("README.md", "docs\n")
        self.commit("one")
        self.git("tag", "v1")

        self.assertTrue(changed("", "v1", self.dir))


if __name__ == "__main__":
    unittest.main()
