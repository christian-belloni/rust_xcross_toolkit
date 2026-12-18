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

    def overwrite(self, path, content):
        with open(os.path.join(self.dir, path), "w") as f:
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

        self.assertTrue(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_no_rebuild_for_unrelated_module_change(self):
        self.overwrite("MODULE.bazel", "module(\n    name = \"test\",\n)\n")
        self.commit("one")
        self.git("tag", "v1")

        self.write("MODULE.bazel", "bazel_dep(name = \"rules_rs\")\n")
        self.commit("two")
        self.git("tag", "v2")

        self.assertFalse(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_rebuild_for_crate_hub_change(self):
        self.overwrite(
            "MODULE.bazel",
            "crate.from_cargo(\n    name = \"rust_xcross_toolkit_uniffi_bindgen_crates\",\n"
            "    cargo_toml = \"//tools/uniffi_bindgen:Cargo.toml\",\n)\n",
        )
        self.commit("one")
        self.git("tag", "v1")

        self.overwrite(
            "MODULE.bazel",
            "crate.from_cargo(\n    name = \"rust_xcross_toolkit_uniffi_bindgen_crates\",\n"
            "    cargo_toml = \"//tools/uniffi_bindgen:Cargo.toml\",\n    platform_triples = [],\n)\n",
        )
        self.commit("two")
        self.git("tag", "v2")

        self.assertTrue(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_no_rebuild_for_module_version_bump(self):
        self.overwrite("MODULE.bazel", "module(\n    name = \"test\",\n    version = \"0.1.0\",\n)\n")
        self.commit("one")
        self.git("tag", "v1")

        self.overwrite("MODULE.bazel", "module(\n    name = \"test\",\n    version = \"0.2.0\",\n)\n")
        self.commit("two")
        self.git("tag", "v2")

        self.assertFalse(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_rebuild_for_toolchain_version(self):
        self.overwrite(
            "MODULE.bazel",
            "module(\n    name = \"test\",\n    version = \"0.1.0\",\n)\n\n"
            "rust_toolchains.toolchain(version = \"1.100.0\")\n",
        )
        self.commit("one")
        self.git("tag", "v1")

        self.overwrite(
            "MODULE.bazel",
            "module(\n    name = \"test\",\n    version = \"0.2.0\",\n)\n\n"
            "rust_toolchains.toolchain(version = \"1.101.0\")\n",
        )
        self.commit("two")
        self.git("tag", "v2")

        self.assertTrue(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_no_rebuild_for_unrelated_change(self):
        self.write("tools/uniffi_bindgen/src/lib.rs", "one\n")
        self.commit("one")
        self.git("tag", "v1")

        self.write("README.md", "docs\n")
        self.commit("two")
        self.git("tag", "v2")

        self.assertFalse(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_no_rebuild_for_load_rename(self):
        self.write(
            "rust_xcross_toolkit/uniffi/private/binary_repository.bzl",
            'load("@rust_xcross_toolkit//toolchains:toolchain.bzl", "declare_uniffi_toolchain")\n',
        )
        self.commit("one")
        self.git("tag", "v1")

        self.overwrite(
            "rust_xcross_toolkit/uniffi/private/binary_repository.bzl",
            'load("@rust_xcross_toolkit//toolchains:uniffi_toolchain.bzl", "declare_uniffi_toolchain")\n',
        )
        self.commit("two")
        self.git("tag", "v2")

        self.assertFalse(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_no_rebuild_for_moved_binary_repository(self):
        self.write("rust_xcross_toolkit/private/binary_repository.bzl", "one\n")
        self.commit("one")
        self.git("tag", "v1")

        os.makedirs(os.path.join(self.dir, "rust_xcross_toolkit/uniffi/private"))
        self.git("mv", "rust_xcross_toolkit/private/binary_repository.bzl",
                 "rust_xcross_toolkit/uniffi/private/binary_repository.bzl")
        self.commit("move")
        self.git("tag", "v2")

        self.assertFalse(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_rebuild_for_binary_repository_change(self):
        self.write("rust_xcross_toolkit/uniffi/private/binary_repository.bzl", "one\n")
        self.commit("one")
        self.git("tag", "v1")

        self.overwrite("rust_xcross_toolkit/uniffi/private/binary_repository.bzl", "two\n")
        self.commit("two")
        self.git("tag", "v2")

        self.assertTrue(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_rebuild_without_previous_tag(self):
        self.write("README.md", "docs\n")
        self.commit("one")
        self.git("tag", "v1")

        self.assertTrue(changed("uniffi-bindgen", "", "v1", self.dir))

    def test_only_the_changed_binary_rebuilds(self):
        self.write("tools/uniffi_bindgen/src/lib.rs", "one\n")
        self.write("tools/store_upload/src/main.rs", "one\n")
        self.write("tools/pkg_pack/src/main.rs", "one\n")
        self.commit("one")
        self.git("tag", "v1")

        self.write("tools/store_upload/src/main.rs", "two\n")
        self.commit("two")
        self.git("tag", "v2")

        self.assertTrue(changed("store-upload", "v1", "v2", self.dir))
        self.assertFalse(changed("uniffi-bindgen", "v1", "v2", self.dir))
        self.assertFalse(changed("pkg-pack", "v1", "v2", self.dir))

    def test_crate_hubs_are_per_binary(self):
        module = (
            "crate.from_cargo(\n    name = \"store_upload_crates\",\n)\n"
            "crate.from_cargo(\n    name = \"pkg_pack_crates\",\n)\n"
        )
        self.overwrite("MODULE.bazel", module)
        self.commit("one")
        self.git("tag", "v1")

        self.overwrite(
            "MODULE.bazel",
            module.replace(
                "    name = \"pkg_pack_crates\",\n",
                "    name = \"pkg_pack_crates\",\n    platform_triples = [\"x86_64-apple-darwin\"],\n",
            ),
        )
        self.commit("two")
        self.git("tag", "v2")

        self.assertTrue(changed("pkg-pack", "v1", "v2", self.dir))
        self.assertFalse(changed("store-upload", "v1", "v2", self.dir))
        self.assertFalse(changed("uniffi-bindgen", "v1", "v2", self.dir))

    def test_unknown_binary(self):
        with self.assertRaises(ValueError):
            changed("unknown", "v1", "v2", self.dir)


if __name__ == "__main__":
    unittest.main()
