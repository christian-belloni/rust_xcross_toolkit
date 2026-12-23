import os
import shutil
import subprocess
import tempfile
import unittest

from ci.binaries_changed import attested, changed, image_changed

GIT = shutil.which("git")


@unittest.skipUnless(GIT, "git is required")
class ImageChangedTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        subprocess.run(["git", "init", "-q"], cwd=self.dir, check=True)
        subprocess.run(["git", "config", "user.email", "t@example.com"], cwd=self.dir, check=True)
        subprocess.run(["git", "config", "user.name", "T"], cwd=self.dir, check=True)

    def tearDown(self):
        shutil.rmtree(self.dir)

    def commit(self, message):
        subprocess.run(["git", "add", "-A"], cwd=self.dir, check=True)
        subprocess.run(["git", "commit", "-qm", message], cwd=self.dir, check=True)

    def write(self, path, content):
        full = os.path.join(self.dir, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w") as f:
            f.write(content)

    def test_rebuild_when_the_server_changes(self):
        self.write("MODULE.bazel", "module(name = \"test\")\n")
        self.commit("one")
        subprocess.run(["git", "tag", "v1"], cwd=self.dir, check=True)
        self.write("tools/secret_store/src/main.rs", "fn main() {}\n")
        self.commit("two")
        subprocess.run(["git", "tag", "v2"], cwd=self.dir, check=True)
        self.assertTrue(image_changed("v1", "v2", self.dir))

    def test_reuse_for_unrelated_changes(self):
        self.write("MODULE.bazel", "module(name = \"test\")\n")
        self.commit("one")
        subprocess.run(["git", "tag", "v1"], cwd=self.dir, check=True)
        self.write("docs/secret_store.md", "docs\n")
        self.commit("two")
        subprocess.run(["git", "tag", "v2"], cwd=self.dir, check=True)
        self.assertFalse(image_changed("v1", "v2", self.dir))


class _Result:
    def __init__(self, returncode):
        self.returncode = returncode


class AttestedTest(unittest.TestCase):
    def _download(self, arguments):
        directory = arguments[arguments.index("--dir") + 1]
        name = arguments[arguments.index("--pattern") + 1]
        with open(os.path.join(directory, name), "wb") as f:
            f.write(b"archive")
        return _Result(0)

    def test_attested_downloads_and_verifies(self):
        calls = []

        def run(arguments):
            calls.append(arguments)
            if arguments[1:3] == ["release", "download"]:
                return self._download(arguments)
            return _Result(0)

        self.assertTrue(attested("owner/repo", "v1.0.0", "tool", "triple", run))
        self.assertEqual(calls[-1][1:3], ["attestation", "verify"])
        self.assertTrue(calls[-1][3].endswith("tool-1.0.0-triple.tar.gz"))

    def test_attested_false_when_download_fails(self):
        self.assertFalse(
            attested("owner/repo", "v1.0.0", "tool", "triple", lambda arguments: _Result(1))
        )

    def test_attested_false_when_verification_fails(self):
        def run(arguments):
            if arguments[1:3] == ["release", "download"]:
                return self._download(arguments)
            return _Result(1)

        self.assertFalse(attested("owner/repo", "v1.0.0", "tool", "triple", run))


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
